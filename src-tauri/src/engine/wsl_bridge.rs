use crate::configuration::AppSettings;
use crate::diagnostics::AppErrorPayload;
use crate::discovery::prober::{decode_possible_utf16, spawn_bounded_pipe_reader};
use crate::engine::path_bridge::{
    validate_wsl_distro_name, validate_wsl_posix_path, win_to_wsl_path,
};
use crate::engine::types::{
    CapabilityExecutionMode, EngineCapabilityDescriptor, EngineConnectionState, EngineHealthReport,
    EngineRunEvent, EngineRunRecord, EngineStatusSnapshot, EngineStepResult, EngineStepStatus,
    ExecuteReadOnlyRequest, OperationPlan, OperationPlanRequest, OperationPreset,
    OperationSelectionMode, PlannedOperationStep, ReaAdapterHealth, ReaArtifactContent,
    ReaArtifactListResponse, ReaArtifactSource, ReaArtifactSummary, ReaControllerStatus,
    ReaToolchainsSnapshot, RejectedOperationItem, ENGINE_BRIDGE_PROTOCOL_VERSION,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_ENGINE_OUTPUT_BYTES: usize = 524_288; // 512 KB bounded stdout/stderr
const MAX_ARTIFACT_PREVIEW_BYTES: usize = 262_144; // 256 KB bounded read-only preview
const MAX_WINDOWS_ARTIFACTS: usize = 150;
const MAX_WSL_ARTIFACTS: usize = 200;

const SAFE_TEXT_EXTENSIONS: &[&str] = &[
    "json", "md", "txt", "log", "c", "h", "hpp", "cpp", "ps1", "yaml", "yml", "jsonl", "cmake",
];

const UNTRUSTED_ARTIFACT_NOTICE: &str =
    "Read-only preview. Imported files, generated reports, and external artifacts are treated strictly as untrusted data and never executed.";

pub const READ_ONLY_OPERATION_IDS: &[&str] = &[
    "rea_controller_validate_path",
    "rea_classify",
    "rea_discover",
    "rea_inventory",
    "rea_adapters_status",
    "rea_toolchains",
];

#[derive(Debug, Clone)]
pub struct ProcessExecResult {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub cancelled: bool,
}

/// Runs a fixed-argv subprocess with strict timeout, cooperative cancellation,
/// bounded output pipes, and zero console window flash on Windows.
/// Never passes arguments through a shell interpreter.
pub fn run_fixed_argv_cancellable(
    program: &str,
    args: &[&str],
    stdin_payload: Option<&[u8]>,
    timeout_ms: u64,
    cancel: &AtomicBool,
) -> Result<ProcessExecResult, AppErrorPayload> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(ProcessExecResult {
            success: false,
            exit_code: None,
            stdout: String::new(),
            stderr: String::new(),
            timed_out: false,
            cancelled: true,
        });
    }

    let mut cmd = Command::new(program);
    cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());

    if stdin_payload.is_some() {
        cmd.stdin(Stdio::piped());
    } else {
        cmd.stdin(Stdio::null());
    }

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd.spawn().map_err(|err| {
        AppErrorPayload::new(
            "ENGINE_SPAWN_FAILED",
            format!("Unable to launch engine transport '{program}'."),
            format!("Process spawn error for {program}: {err}"),
            "Verify WSL2 is installed and running, or switch to Offline Mode.",
            true,
        )
    })?;

    if let Some(payload) = stdin_payload {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(payload);
            let _ = stdin.flush();
        }
    }

    let stdout_pipe = child.stdout.take().ok_or_else(|| {
        AppErrorPayload::new(
            "ENGINE_PIPE_FAILED",
            "Failed to attach stdout pipe to engine bridge.",
            "Child stdout handle missing.",
            "Retry the operation.",
            true,
        )
    })?;
    let stderr_pipe = child.stderr.take().ok_or_else(|| {
        AppErrorPayload::new(
            "ENGINE_PIPE_FAILED",
            "Failed to attach stderr pipe to engine bridge.",
            "Child stderr handle missing.",
            "Retry the operation.",
            true,
        )
    })?;

    let (out_buf, out_done) = spawn_bounded_pipe_reader(stdout_pipe, MAX_ENGINE_OUTPUT_BYTES);
    let (err_buf, err_done) = spawn_bounded_pipe_reader(stderr_pipe, MAX_ENGINE_OUTPUT_BYTES);

    let start = Instant::now();
    let timeout = Duration::from_millis(timeout_ms.clamp(2_000, 300_000));
    let mut timed_out = false;
    let mut cancelled = false;
    let mut exit_status = None;

    loop {
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_status = Some(status);
                break;
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
        }
    }

    if !timed_out && !cancelled {
        let _ = out_done.recv_timeout(Duration::from_millis(600));
        let _ = err_done.recv_timeout(Duration::from_millis(400));
    }

    let out_bytes = out_buf.lock().map(|g| g.clone()).unwrap_or_default();
    let err_bytes = err_buf.lock().map(|g| g.clone()).unwrap_or_default();

    Ok(ProcessExecResult {
        success: !timed_out && !cancelled && exit_status.map(|s| s.success()).unwrap_or(false),
        exit_code: exit_status.and_then(|s| s.code()),
        stdout: decode_possible_utf16(&out_bytes),
        stderr: decode_possible_utf16(&err_bytes),
        timed_out,
        cancelled,
    })
}

pub struct WslReaEngineBridge {
    latest_status: Mutex<EngineStatusSnapshot>,
}

impl Default for WslReaEngineBridge {
    fn default() -> Self {
        Self::new(None)
    }
}

impl WslReaEngineBridge {
    pub fn new(initial_status: Option<EngineStatusSnapshot>) -> Self {
        let status = initial_status.unwrap_or(EngineStatusSnapshot {
            state: EngineConnectionState::Disconnected,
            engine_name: "REA Autopilot (External Engine)".to_string(),
            engine_version: None,
            bridge_protocol_version: ENGINE_BRIDGE_PROTOCOL_VERSION.to_string(),
            live_execution_enabled: false,
            offline_mode_available: true,
            summary:
                "WSL2 Read-Only Engine Bridge ready. Run Check Health to verify live REA Autopilot connectivity."
                    .to_string(),
        });
        Self {
            latest_status: Mutex::new(status),
        }
    }

    pub fn update_status(&self, status: EngineStatusSnapshot) {
        if let Ok(mut guard) = self.latest_status.lock() {
            *guard = status;
        }
    }

    pub fn current_status(&self) -> EngineStatusSnapshot {
        self.latest_status
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| EngineStatusSnapshot {
                state: EngineConnectionState::Disconnected,
                engine_name: "REA Autopilot (External Engine)".to_string(),
                engine_version: None,
                bridge_protocol_version: ENGINE_BRIDGE_PROTOCOL_VERSION.to_string(),
                live_execution_enabled: false,
                offline_mode_available: true,
                summary: "Engine bridge status unavailable; offline mode remains active."
                    .to_string(),
            })
    }
}

pub fn make_correlation_id() -> String {
    let raw = Uuid::new_v4().simple().to_string();
    format!("AB-ENG-{}", raw[..8].to_uppercase())
}

pub fn resolve_engine_paths(
    settings: &AppSettings,
    cached_engine_path: Option<&str>,
    distro: &str,
    timeout_ms: u64,
    cancel: &AtomicBool,
) -> (String, Option<String>, Option<String>, Vec<String>) {
    let mut notes = Vec::new();
    let controller_path = if settings.engine.rea_controller_path.trim().is_empty() {
        "/opt/rea-controller/controller.py".to_string()
    } else {
        settings.engine.rea_controller_path.trim().to_string()
    };

    // Priority 1: Explicit setting
    let mut engine_path: Option<String> = if !settings.engine.rea_engine_path.trim().is_empty() {
        Some(settings.engine.rea_engine_path.trim().to_string())
    } else {
        cached_engine_path
            .filter(|s| !s.trim().is_empty())
            .map(|cached| cached.trim().to_string())
    };

    // Priority 2: Dynamic WSL $HOME lookup (never hardcodes a machine-specific username)
    if engine_path.is_none() {
        let probe_code = r#"
import os, pathlib, json
home = pathlib.Path(os.path.expanduser("~"))
candidates = [
    home / "rea-test" / "autopilot" / "engine" / "rea_autopilot.py",
    pathlib.Path("/opt/rea-autopilot/engine/rea_autopilot.py"),
]
found = next((str(p) for p in candidates if p.is_file()), None)
print(json.dumps({"engine_path": found, "home": str(home)}))
"#;
        if let Ok(res) = run_fixed_argv_cancellable(
            "wsl.exe",
            &["-d", distro, "--exec", "python3", "-"],
            Some(probe_code.as_bytes()),
            timeout_ms.min(10_000),
            cancel,
        ) {
            if res.success {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(res.stdout.trim()) {
                    if let Some(ep) = val.get("engine_path").and_then(|v| v.as_str()) {
                        engine_path = Some(ep.to_string());
                        notes.push(format!("Auto-resolved REA engine path via WSL $HOME: {ep}"));
                    }
                }
            }
        }
    }

    let autopilot_root = engine_path.as_deref().and_then(|ep| {
        let trimmed = ep.trim_end_matches('/');
        trimmed
            .strip_suffix("/engine/rea_autopilot.py")
            .map(|s| s.to_string())
            .or_else(|| {
                trimmed
                    .rsplit_once('/')
                    .and_then(|(parent, _)| parent.rsplit_once('/'))
                    .map(|(grand, _)| grand.to_string())
            })
    });

    (controller_path, engine_path, autopilot_root, notes)
}

pub fn probe_engine_health(
    settings: &AppSettings,
    cached_engine_path: Option<&str>,
    cancel: &AtomicBool,
) -> Result<EngineHealthReport, AppErrorPayload> {
    let started = Instant::now();
    let correlation_id = make_correlation_id();
    let distro = validate_wsl_distro_name(if settings.engine.wsl_distro.trim().is_empty() {
        "Ubuntu"
    } else {
        settings.engine.wsl_distro.trim()
    })?;
    let controller_cfg = if settings.engine.rea_controller_path.trim().is_empty() {
        "/opt/rea-controller/controller.py"
    } else {
        settings.engine.rea_controller_path.trim()
    };
    let controller_path = validate_wsl_posix_path(controller_cfg, "REA Controller Path")?;

    // Respect user-selected Offline Mode cleanly without touching WSL.
    if settings.engine.engine_mode == "offline-only" {
        return Ok(EngineHealthReport {
            status: EngineStatusSnapshot {
                state: EngineConnectionState::Disconnected,
                engine_name: "REA Autopilot (External Engine)".to_string(),
                engine_version: None,
                bridge_protocol_version: ENGINE_BRIDGE_PROTOCOL_VERSION.to_string(),
                live_execution_enabled: false,
                offline_mode_available: true,
                summary: "Offline-Only mode is selected in Settings -> Engine. Local projects, saved reports, and cached environment data remain fully accessible.".to_string(),
            },
            checked_at: Utc::now(),
            latency_ms: started.elapsed().as_millis() as u64,
            correlation_id,
            wsl_distro: distro,
            offline_forced_by_setting: true,
            resolved_controller_path: controller_path,
            resolved_engine_path: cached_engine_path.map(|s| s.to_string()),
            resolved_autopilot_root: None,
            controller: None,
            adapters: Vec::new(),
            toolchains: None,
            privilege_boundary_notes: vec![
                "Offline-Only mode active — WSL2 bridge probes were skipped by user configuration.".to_string(),
            ],
            diagnostics: vec!["Switch Engine Mode to 'wsl2-bridge' in Settings -> Engine to reconnect.".to_string()],
        });
    }

    let timeout_ms = (settings.engine.request_timeout_secs.clamp(5, 300) as u64) * 1000;
    let (resolved_ctrl, resolved_engine, resolved_root, mut diagnostics) =
        resolve_engine_paths(settings, cached_engine_path, &distro, timeout_ms, cancel);

    if let Some(ref ep) = resolved_engine {
        validate_wsl_posix_path(ep, "REA Engine Path")?;
    }

    let mut privilege_boundary_notes = Vec::new();
    let mut controller: Option<ReaControllerStatus> = None;

    // 1. Probe read-only REA controller status via fixed-argv (--exec bypasses WSL shell)
    match run_fixed_argv_cancellable(
        "wsl.exe",
        &["-d", &distro, "--exec", "python3", &resolved_ctrl, "status"],
        None,
        timeout_ms,
        cancel,
    ) {
        Ok(res) if res.success => match parse_controller_status_json(&res.stdout) {
            Ok(parsed) => {
                diagnostics.push(format!(
                    "Controller responded: service={} mode={} stage={}",
                    parsed.service, parsed.mode, parsed.deployment_stage
                ));
                if !parsed.execution_allowed {
                    privilege_boundary_notes.push(
                            "REA Controller reports mode=read_only (execution_allowed=false, binary_execution_enabled=false). Antibits honors this read-only boundary."
                                .to_string(),
                        );
                }
                privilege_boundary_notes.push(
                        "Controller job DB (/var/lib/rea-controller/jobs/autopilot.db) is isolated to the rea-controller service account; Antibits never invokes sudo or privilege escalation."
                            .to_string(),
                    );
                controller = Some(parsed);
            }
            Err(e) => {
                diagnostics.push(format!("Controller status JSON parse error: {e}"));
            }
        },
        Ok(res) if res.timed_out => {
            diagnostics.push(format!(
                "Timed out waiting for REA Controller status after {}s.",
                timeout_ms / 1000
            ));
        }
        Ok(res) => {
            diagnostics.push(format!(
                "REA Controller unavailable (exit {:?}): {}",
                res.exit_code,
                res.stderr.trim().chars().take(200).collect::<String>()
            ));
        }
        Err(err) => {
            diagnostics.push(format!("WSL transport failed: {}", err.technical_details));
        }
    }

    // 2. Probe REA Autopilot V2 adapters-status & toolchains via fixed-argv
    let mut adapters: Vec<ReaAdapterHealth> = Vec::new();
    let mut toolchains: Option<ReaToolchainsSnapshot> = None;
    let mut engine_responsive = false;

    if let Some(ref engine_script) = resolved_engine {
        match run_fixed_argv_cancellable(
            "wsl.exe",
            &[
                "-d",
                &distro,
                "--exec",
                "python3",
                engine_script,
                "adapters-status",
            ],
            None,
            timeout_ms,
            cancel,
        ) {
            Ok(res) if res.success => match parse_adapters_status_json(&res.stdout) {
                Ok(parsed) => {
                    engine_responsive = true;
                    let avail = parsed.iter().filter(|a| a.available).count();
                    diagnostics.push(format!(
                            "REA Autopilot V2 adapters-status succeeded ({avail}/{} adapters available).",
                            parsed.len()
                        ));
                    adapters = parsed;
                }
                Err(e) => diagnostics.push(format!("adapters-status parse warning: {e}")),
            },
            Ok(res) if res.timed_out => {
                diagnostics.push("REA Autopilot V2 adapters-status timed out.".to_string());
            }
            Ok(res) => {
                diagnostics.push(format!(
                    "REA Autopilot V2 adapters-status failed (exit {:?}): {}",
                    res.exit_code,
                    res.stderr.trim().chars().take(200).collect::<String>()
                ));
            }
            Err(err) => {
                diagnostics.push(format!(
                    "adapters-status spawn error: {}",
                    err.technical_details
                ));
            }
        }

        if engine_responsive && !cancel.load(Ordering::Relaxed) {
            if let Ok(res) = run_fixed_argv_cancellable(
                "wsl.exe",
                &[
                    "-d",
                    &distro,
                    "--exec",
                    "python3",
                    engine_script,
                    "toolchains",
                ],
                None,
                timeout_ms,
                cancel,
            ) {
                if res.success {
                    if let Ok(parsed) = serde_json::from_str::<ReaToolchainsSnapshot>(&res.stdout) {
                        let wsl_ok = parsed.wsl.values().filter(|&&v| v).count();
                        diagnostics.push(format!(
                            "REA Autopilot V2 toolchains audited ({wsl_ok}/{} WSL compilers & runtimes active).",
                            parsed.wsl.len()
                        ));
                        toolchains = Some(parsed);
                    }
                }
            }
        }
    } else {
        diagnostics.push(
            "REA Autopilot V2 script path not configured or auto-detected; configure it in Settings -> Engine."
                .to_string(),
        );
    }

    let connected = controller.is_some() || engine_responsive;
    let engine_version = if engine_responsive {
        Some(match &controller {
            Some(c) => format!("REA Autopilot V2 CLI ({} / {})", c.mode, c.deployment_stage),
            None => "REA Autopilot V2 CLI".to_string(),
        })
    } else {
        controller
            .as_ref()
            .map(|c| format!("REA Controller ({} / {})", c.mode, c.deployment_stage))
    };

    let status = if connected {
        EngineStatusSnapshot {
            state: EngineConnectionState::ConnectedReadOnly,
            engine_name: "REA Autopilot (External WSL2 Engine)".to_string(),
            engine_version,
            bridge_protocol_version: ENGINE_BRIDGE_PROTOCOL_VERSION.to_string(),
            live_execution_enabled: engine_responsive || controller.is_some(),
            offline_mode_available: true,
            summary: format!(
                "Connected (Read-Only) via WSL2 '{distro}'. Controller: {}. V2 Engine: {} ({}/{} adapters ready). Gated write/sandbox jobs activate in Phase 5.",
                if controller.is_some() { "Online" } else { "Unavailable" },
                if engine_responsive { "Online" } else { "Unavailable" },
                adapters.iter().filter(|a| a.available).count(),
                adapters.len()
            ),
        }
    } else {
        EngineStatusSnapshot {
            state: EngineConnectionState::Disconnected,
            engine_name: "REA Autopilot (External WSL2 Engine)".to_string(),
            engine_version: None,
            bridge_protocol_version: ENGINE_BRIDGE_PROTOCOL_VERSION.to_string(),
            live_execution_enabled: false,
            offline_mode_available: true,
            summary: format!(
                "REA Autopilot engine is offline or unreachable in WSL2 '{distro}'. Offline Mode remains active for opening projects, viewing saved reports, and editing settings."
            ),
        }
    };

    Ok(EngineHealthReport {
        status,
        checked_at: Utc::now(),
        latency_ms: started.elapsed().as_millis() as u64,
        correlation_id,
        wsl_distro: distro,
        offline_forced_by_setting: false,
        resolved_controller_path: resolved_ctrl,
        resolved_engine_path: resolved_engine,
        resolved_autopilot_root: resolved_root,
        controller,
        adapters,
        toolchains,
        privilege_boundary_notes,
        diagnostics,
    })
}

pub fn parse_controller_status_json(raw: &str) -> Result<ReaControllerStatus, String> {
    #[derive(Deserialize)]
    struct RawCtrl {
        service: String,
        mode: String,
        execution_allowed: bool,
        approval_issuance_enabled: bool,
        binary_execution_enabled: bool,
        deployment_stage: String,
    }
    let parsed: RawCtrl = serde_json::from_str(raw.trim()).map_err(|e| e.to_string())?;
    Ok(ReaControllerStatus {
        service: parsed.service,
        mode: parsed.mode,
        execution_allowed: parsed.execution_allowed,
        approval_issuance_enabled: parsed.approval_issuance_enabled,
        binary_execution_enabled: parsed.binary_execution_enabled,
        deployment_stage: parsed.deployment_stage,
    })
}

pub fn parse_adapters_status_json(raw: &str) -> Result<Vec<ReaAdapterHealth>, String> {
    let map: BTreeMap<String, serde_json::Value> =
        serde_json::from_str(raw.trim()).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for (id, val) in map {
        let tool = val
            .get("tool")
            .and_then(|v| v.as_str())
            .unwrap_or(&id)
            .to_string();
        let available = val
            .get("available")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let version = val
            .get("version")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .or_else(|| {
                let cmake = val.get("cmake_version").and_then(|v| v.as_str());
                let ninja = val.get("ninja_version").and_then(|v| v.as_str());
                match (cmake, ninja) {
                    (Some(c), Some(n)) => Some(format!("{c} / ninja {n}")),
                    (Some(c), None) => Some(c.to_string()),
                    _ => None,
                }
            });
        let path = val
            .get("path")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let capabilities = val
            .get("capabilities")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let note = val
            .get("sandbox_note")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        out.push(ReaAdapterHealth {
            id,
            tool,
            available,
            version,
            path,
            capabilities,
            note,
        });
    }
    Ok(out)
}

/// Builds the honest, capability-driven catalog of operations exposed by REA Autopilot.
/// Never invents capabilities the engine does not support, and strictly labels gated
/// Phase 5 operations as unavailable for execution in Phase 4.
pub fn discover_capabilities_from_health(
    health: Option<&EngineHealthReport>,
) -> Vec<EngineCapabilityDescriptor> {
    let controller_ok = health.and_then(|h| h.controller.as_ref()).is_some();
    let engine_ok = health
        .map(|h| {
            h.status.state == EngineConnectionState::ConnectedReadOnly
                && h.resolved_engine_path.is_some()
                && !h.adapters.is_empty()
        })
        .unwrap_or(false);
    let offline_reason = health
        .map(|h| {
            if h.offline_forced_by_setting {
                "Offline-Only mode is enabled in Settings -> Engine.".to_string()
            } else {
                "REA Autopilot WSL2 engine is currently offline or not probed yet.".to_string()
            }
        })
        .unwrap_or_else(|| {
            "Run 'Check Engine Health' to verify live REA connectivity.".to_string()
        });

    let adapter_avail = |id: &str| -> bool {
        health
            .map(|h| h.adapters.iter().any(|a| a.id == id && a.available))
            .unwrap_or(false)
    };

    let build_tool_split = |required: &[&str]| -> (Vec<String>, Vec<String>, Vec<String>) {
        let req: Vec<String> = required.iter().map(|s| s.to_string()).collect();
        let mut avail = Vec::new();
        let mut missing = Vec::new();
        for tool in required {
            let is_ok = match *tool {
                "REA Controller (read-only)" => controller_ok,
                "REA Autopilot V2 CLI" => engine_ok,
                "WSL2 Python 3" => controller_ok || engine_ok,
                "DIE (diec)" => adapter_avail("diec"),
                "CMake + Ninja + MinGW-w64" => adapter_avail("cmake_ninja"),
                "Procmon64 (Sandbox)" => adapter_avail("procmon"),
                "Frida Portable (Sandbox)" => adapter_avail("frida"),
                "ETW / WPR" => adapter_avail("etw_wpr"),
                _ => false,
            };
            if is_ok {
                avail.push(tool.to_string());
            } else {
                missing.push(tool.to_string());
            }
        }
        (req, avail, missing)
    };

    let mut caps = Vec::new();

    // 1. Controller Lexical Path Policy Check
    {
        let (req, avail, missing) =
            build_tool_split(&["REA Controller (read-only)", "WSL2 Python 3"]);
        caps.push(EngineCapabilityDescriptor {
            id: "rea_controller_validate_path".to_string(),
            name: "Controller Path Policy Validation".to_string(),
            category: "File Information".to_string(),
            description:
                "Invokes the unmodified read-only REA Controller to verify Windows path policy, 260-char bounds, reserved device names, and supported PE extensions."
                    .to_string(),
            rea_subcommand: "controller.py validate-path --path <win_path>".to_string(),
            execution_mode: CapabilityExecutionMode::ReadOnly,
            supported_in_phase4: true,
            available_now: controller_ok,
            unavailable_reason: if controller_ok {
                None
            } else {
                Some(offline_reason.clone())
            },
            requires_target: true,
            supported_input_kinds: vec![
                "executable_pe".to_string(),
                "library_dll".to_string(),
            ],
            required_tools: req,
            available_tools: avail,
            missing_tools: missing,
            expected_outputs: vec!["Lexical policy decision JSON (valid, reason)".to_string()],
            required_permissions: vec!["Read-only WSL2 user execution (no elevation)".to_string()],
            isolation_requirements: vec![
                "Lexical inspection only — target file is never opened or executed".to_string(),
            ],
            dependencies: Vec::new(),
        });
    }

    // 2. PE Binary Classification
    {
        let (req, avail, missing) = build_tool_split(&["REA Autopilot V2 CLI", "WSL2 Python 3"]);
        caps.push(EngineCapabilityDescriptor {
            id: "rea_classify".to_string(),
            name: "PE Binary Classification & Export/Import Header Inspection".to_string(),
            category: "File Information".to_string(),
            description:
                "Performs read-only PE header parsing via REA Autopilot V2 to determine architecture, Windows subsystem, application type, exported symbols, and imported DLLs."
                    .to_string(),
            rea_subcommand: "rea_autopilot.py classify --target <wsl_path>".to_string(),
            execution_mode: CapabilityExecutionMode::ReadOnly,
            supported_in_phase4: true,
            available_now: engine_ok,
            unavailable_reason: if engine_ok {
                None
            } else {
                Some(offline_reason.clone())
            },
            requires_target: true,
            supported_input_kinds: vec![
                "executable_pe".to_string(),
                "library_dll".to_string(),
            ],
            required_tools: req,
            available_tools: avail,
            missing_tools: missing,
            expected_outputs: vec![
                "PE classification JSON (app_type, architecture, subsystem, exports[], imports[])"
                    .to_string(),
            ],
            required_permissions: vec!["Read-only file access on target binary".to_string()],
            isolation_requirements: vec![
                "Static PE parsing only — binary execution on host is FORBIDDEN".to_string(),
                "Original input file preserved read-only".to_string(),
            ],
            dependencies: vec!["rea_controller_validate_path".to_string()],
        });
    }

    // 3. Project / Application Discovery
    {
        let (req, avail, missing) = build_tool_split(&["REA Autopilot V2 CLI", "WSL2 Python 3"]);
        caps.push(EngineCapabilityDescriptor {
            id: "rea_discover".to_string(),
            name: "Application Discovery & Provenance Fingerprint Scan".to_string(),
            category: "Project Discovery".to_string(),
            description:
                "Runs complete read-only discovery across a binary or application directory to inventory PEs, scripts, plugins, databases, AI assets, URLs, and compute a bundle SHA-256."
                    .to_string(),
            rea_subcommand: "rea_autopilot.py discover --target <wsl_path>".to_string(),
            execution_mode: CapabilityExecutionMode::ReadOnly,
            supported_in_phase4: true,
            available_now: engine_ok,
            unavailable_reason: if engine_ok {
                None
            } else {
                Some(offline_reason.clone())
            },
            requires_target: true,
            supported_input_kinds: vec![
                "executable_pe".to_string(),
                "library_dll".to_string(),
                "application_directory".to_string(),
                "development_project_file".to_string(),
                "other_file".to_string(),
            ],
            required_tools: req,
            available_tools: avail,
            missing_tools: missing,
            expected_outputs: vec![
                "Verified discovery JSON (bundle_sha256, file inventory, PE metadata, verified_findings)"
                    .to_string(),
            ],
            required_permissions: vec!["Read-only access to target file or folder".to_string()],
            isolation_requirements: vec![
                "Strictly read-only enumeration — no binaries executed and no source files modified"
                    .to_string(),
            ],
            dependencies: Vec::new(),
        });
    }

    // 4. Multi-File Inventory & Dependency Graph
    {
        let (req, avail, missing) = build_tool_split(&["REA Autopilot V2 CLI", "WSL2 Python 3"]);
        caps.push(EngineCapabilityDescriptor {
            id: "rea_inventory".to_string(),
            name: "PE Dependency Graph & Multi-File Inventory".to_string(),
            category: "Dependency Inspection".to_string(),
            description:
                "Constructs an internal vs Windows system vs unresolved external DLL dependency graph for a PE binary or application folder."
                    .to_string(),
            rea_subcommand: "rea_autopilot.py inventory --target <wsl_path>".to_string(),
            execution_mode: CapabilityExecutionMode::ReadOnly,
            supported_in_phase4: true,
            available_now: engine_ok,
            unavailable_reason: if engine_ok {
                None
            } else {
                Some(offline_reason.clone())
            },
            requires_target: true,
            supported_input_kinds: vec![
                "executable_pe".to_string(),
                "library_dll".to_string(),
                "application_directory".to_string(),
            ],
            required_tools: req,
            available_tools: avail,
            missing_tools: missing,
            expected_outputs: vec![
                "Dependency graph JSON (internal_dependencies, windows_system_dependencies, unresolved_external_dependencies)"
                    .to_string(),
            ],
            required_permissions: vec!["Read-only access to target file or folder".to_string()],
            isolation_requirements: vec![
                "Static import-table inspection only — zero execution".to_string(),
            ],
            dependencies: vec!["rea_discover".to_string()],
        });
    }

    // 5. V2 Adapters Diagnostics Probe
    {
        let (req, avail, missing) = build_tool_split(&[
            "REA Autopilot V2 CLI",
            "DIE (diec)",
            "Procmon64 (Sandbox)",
            "Frida Portable (Sandbox)",
            "ETW / WPR",
            "CMake + Ninja + MinGW-w64",
        ]);
        caps.push(EngineCapabilityDescriptor {
            id: "rea_adapters_status".to_string(),
            name: "Engine V2 Adapter Diagnostics Probe".to_string(),
            category: "Report Generation".to_string(),
            description:
                "Queries live availability, binary paths, versions, and declared capabilities for all REA V2 adapters (DIE, Procmon64, Frida, ETW/WPR, CMake/Ninja)."
                    .to_string(),
            rea_subcommand: "rea_autopilot.py adapters-status".to_string(),
            execution_mode: CapabilityExecutionMode::ReadOnly,
            supported_in_phase4: true,
            available_now: engine_ok,
            unavailable_reason: if engine_ok {
                None
            } else {
                Some(offline_reason.clone())
            },
            requires_target: false,
            supported_input_kinds: Vec::new(),
            required_tools: req,
            available_tools: avail,
            missing_tools: missing,
            expected_outputs: vec!["Adapter availability and capability matrix JSON".to_string()],
            required_permissions: vec!["Read-only WSL2 probe".to_string()],
            isolation_requirements: vec!["Host and sandbox tools are probed read-only".to_string()],
            dependencies: Vec::new(),
        });
    }

    // 6. Compiler & Runtime Toolchain Audit
    {
        let (req, avail, missing) =
            build_tool_split(&["REA Autopilot V2 CLI", "CMake + Ninja + MinGW-w64"]);
        caps.push(EngineCapabilityDescriptor {
            id: "rea_toolchains".to_string(),
            name: "Build & Cross-Compilation Toolchain Audit".to_string(),
            category: "Build Verification".to_string(),
            description:
                "Audits verified local WSL2 compilers (MinGW-w64, GCC, CMake, Ninja, Java, Node), Python modules, and Windows host runtimes without installing packages."
                    .to_string(),
            rea_subcommand: "rea_autopilot.py toolchains".to_string(),
            execution_mode: CapabilityExecutionMode::ReadOnly,
            supported_in_phase4: true,
            available_now: engine_ok,
            unavailable_reason: if engine_ok {
                None
            } else {
                Some(offline_reason.clone())
            },
            requires_target: false,
            supported_input_kinds: Vec::new(),
            required_tools: req,
            available_tools: avail,
            missing_tools: missing,
            expected_outputs: vec![
                "Toolchain audit JSON (wsl compilers, python_modules, windows_host runtimes)"
                    .to_string(),
            ],
            required_permissions: vec!["Read-only WSL2 environment query".to_string()],
            isolation_requirements: vec!["Zero package installation or modification".to_string()],
            dependencies: Vec::new(),
        });
    }

    // --- Honest Gated Operations Deferred to Phase 5 (Never Pretended Functional in Phase 4) ---

    let (st_req, st_avail, st_missing) = build_tool_split(&["REA Autopilot V2 CLI", "DIE (diec)"]);
    caps.push(EngineCapabilityDescriptor {
        id: "rea_analyze_gated".to_string(),
        name: "Gated Two-Tier Static Analysis (Ghidra)".to_string(),
        category: "Static Analysis".to_string(),
        description:
            "Long-running batched headless Ghidra decompilation and Tier 1/Tier 2 static specification generation."
                .to_string(),
        rea_subcommand: "rea_autopilot.py analyze".to_string(),
        execution_mode: CapabilityExecutionMode::GatedPhase5,
        supported_in_phase4: false,
        available_now: false,
        unavailable_reason: Some(
            "Requires Phase 5 Job Pipeline, approval gates, and resumable checkpoint tracking."
                .to_string(),
        ),
        requires_target: true,
        supported_input_kinds: vec!["executable_pe".to_string(), "library_dll".to_string()],
        required_tools: st_req,
        available_tools: st_avail,
        missing_tools: st_missing,
        expected_outputs: vec![
            "tier1_handoff_bundle.json".to_string(),
            "tier2_analysis_report.md".to_string(),
        ],
        required_permissions: vec!["Explicit user job approval (Phase 5)".to_string()],
        isolation_requirements: vec![
            "Dedicated per-job workspace directory inside WSL2".to_string(),
        ],
        dependencies: vec!["rea_discover".to_string()],
    });

    let (sb_req, sb_avail, sb_missing) = build_tool_split(&[
        "REA Autopilot V2 CLI",
        "Procmon64 (Sandbox)",
        "Frida Portable (Sandbox)",
        "ETW / WPR",
    ]);
    caps.push(EngineCapabilityDescriptor {
        id: "rea_record_feature".to_string(),
        name: "Isolated Windows Sandbox Behavioral Recording".to_string(),
        category: "Isolated Behavioral Testing".to_string(),
        description:
            "Prepares disposable Windows Sandbox sessions with Procmon/Frida/ETW tracing for authorized behavioral verification."
                .to_string(),
        rea_subcommand: "rea_autopilot.py record-feature / prepare-sandbox".to_string(),
        execution_mode: CapabilityExecutionMode::GatedPhase5,
        supported_in_phase4: false,
        available_now: false,
        unavailable_reason: Some(
            "Requires explicit execution approval and Phase 5 sandbox job orchestration."
                .to_string(),
        ),
        requires_target: true,
        supported_input_kinds: vec!["executable_pe".to_string(), "library_dll".to_string()],
        required_tools: sb_req,
        available_tools: sb_avail,
        missing_tools: sb_missing,
        expected_outputs: vec!["Disposable .wsb configuration & sandbox trace reports".to_string()],
        required_permissions: vec![
            "Explicit execution approval gate (binary execution strictly inside Windows Sandbox)"
                .to_string(),
        ],
        isolation_requirements: vec![
            "Disposable Windows Sandbox with vGPU disabled and read-only host mounts".to_string(),
        ],
        dependencies: vec!["rea_analyze_gated".to_string()],
    });

    let (doc_req, doc_avail, doc_missing) = build_tool_split(&["REA Autopilot V2 CLI"]);
    caps.push(EngineCapabilityDescriptor {
        id: "rea_plan_architecture".to_string(),
        name: "Software Specification & Architecture Plan".to_string(),
        category: "Software Documentation".to_string(),
        description:
            "Generates offline architecture and acceptance specifications from verified static/dynamic evidence."
                .to_string(),
        rea_subcommand: "rea_autopilot.py plan".to_string(),
        execution_mode: CapabilityExecutionMode::GatedPhase5,
        supported_in_phase4: false,
        available_now: false,
        unavailable_reason: Some(
            "Activates in Phase 5 after gated static analysis jobs produce verified evidence."
                .to_string(),
        ),
        requires_target: true,
        supported_input_kinds: vec![
            "executable_pe".to_string(),
            "library_dll".to_string(),
            "application_directory".to_string(),
        ],
        required_tools: doc_req,
        available_tools: doc_avail,
        missing_tools: doc_missing,
        expected_outputs: vec!["Architecture & acceptance plan markdown/JSON".to_string()],
        required_permissions: vec!["Workspace write permission inside job directory".to_string()],
        isolation_requirements: vec!["Offline local processing only".to_string()],
        dependencies: vec!["rea_analyze_gated".to_string()],
    });

    let (reg_req, reg_avail, reg_missing) =
        build_tool_split(&["REA Autopilot V2 CLI", "CMake + Ninja + MinGW-w64"]);
    caps.push(EngineCapabilityDescriptor {
        id: "rea_build_verify".to_string(),
        name: "Clean-Room Build & Regression Verification".to_string(),
        category: "Regression Testing".to_string(),
        description:
            "Compiles modular clean-room CMake/Ninja/MinGW artifacts and verifies cryptographic provenance bindings."
                .to_string(),
        rea_subcommand: "rea_autopilot.py build-cmake / verify-bindings".to_string(),
        execution_mode: CapabilityExecutionMode::GatedPhase5,
        supported_in_phase4: false,
        available_now: false,
        unavailable_reason: Some(
            "Activates in Phase 5 with structured build job tracking and checkpoints.".to_string(),
        ),
        requires_target: true,
        supported_input_kinds: vec!["application_directory".to_string()],
        required_tools: reg_req,
        available_tools: reg_avail,
        missing_tools: reg_missing,
        expected_outputs: vec![
            "Build verification log & CHECKSUMS.txt provenance report".to_string(),
        ],
        required_permissions: vec!["Explicit build approval in Phase 5".to_string()],
        isolation_requirements: vec![
            "Build outputs isolated from imported original inputs".to_string(),
        ],
        dependencies: vec!["rea_toolchains".to_string()],
    });

    caps
}

pub fn built_in_operation_presets() -> Vec<OperationPreset> {
    let ts = DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());
    vec![
        OperationPreset {
            id: "builtin-pe-readonly-triage".to_string(),
            name: "PE Binary Read-Only Triage".to_string(),
            description:
                "Validates Windows path policy via REA Controller, classifies PE headers/exports/imports, runs discovery, and builds the DLL dependency graph."
                    .to_string(),
            operation_ids: vec![
                "rea_controller_validate_path".to_string(),
                "rea_classify".to_string(),
                "rea_discover".to_string(),
                "rea_inventory".to_string(),
            ],
            built_in: true,
            created_at: ts,
            updated_at: ts,
        },
        OperationPreset {
            id: "builtin-folder-inventory".to_string(),
            name: "Application Folder Discovery & Dependencies".to_string(),
            description:
                "Performs read-only multi-file discovery and PE dependency graphing across an imported application directory."
                    .to_string(),
            operation_ids: vec!["rea_discover".to_string(), "rea_inventory".to_string()],
            built_in: true,
            created_at: ts,
            updated_at: ts,
        },
        OperationPreset {
            id: "builtin-engine-env-audit".to_string(),
            name: "Engine Adapters & Toolchain Audit".to_string(),
            description:
                "Runs read-only V2 adapter diagnostics and compiler/runtime toolchain verification with no project target required."
                    .to_string(),
            operation_ids: vec![
                "rea_adapters_status".to_string(),
                "rea_toolchains".to_string(),
            ],
            built_in: true,
            created_at: ts,
            updated_at: ts,
        },
    ]
}

/// Validates and builds a Section 12 Pre-Execution Operation Plan for Recommended, Custom, or Preset mode.
pub fn build_operation_plan(
    req: &OperationPlanRequest,
    capabilities: &[EngineCapabilityDescriptor],
    presets: &[OperationPreset],
    engine_online: bool,
) -> OperationPlan {
    let cap_map: BTreeMap<&str, &EngineCapabilityDescriptor> =
        capabilities.iter().map(|c| (c.id.as_str(), c)).collect();

    let mut blocking_reasons: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut rejected: Vec<RejectedOperationItem> = Vec::new();

    // Validate & translate target Windows path if supplied
    let target_path = req
        .target_path
        .as_deref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut target_wsl_path: Option<String> = None;
    if let Some(ref wp) = target_path {
        match win_to_wsl_path(wp) {
            Ok(wsl) => target_wsl_path = Some(wsl),
            Err(err) => {
                blocking_reasons.push(format!("Invalid target path: {}", err.message));
            }
        }
    }

    // Determine candidate operation IDs based on mode
    let mut preset_name: Option<String> = None;
    let candidate_ids: Vec<String> = match req.mode {
        OperationSelectionMode::Recommended => match req.target_input_kind.as_deref() {
            Some("executable_pe") | Some("library_dll") => vec![
                "rea_controller_validate_path".to_string(),
                "rea_classify".to_string(),
                "rea_discover".to_string(),
                "rea_inventory".to_string(),
            ],
            Some("application_directory") => vec![
                "rea_discover".to_string(),
                "rea_inventory".to_string(),
                "rea_adapters_status".to_string(),
            ],
            Some(_) => vec![
                "rea_discover".to_string(),
                "rea_adapters_status".to_string(),
            ],
            None => vec![
                "rea_adapters_status".to_string(),
                "rea_toolchains".to_string(),
            ],
        },
        OperationSelectionMode::Custom => req.custom_operation_ids.clone(),
        OperationSelectionMode::Preset => {
            if let Some(pid) = req.preset_id.as_deref() {
                if let Some(p) = presets.iter().find(|p| p.id == pid) {
                    preset_name = Some(p.name.clone());
                    p.operation_ids.clone()
                } else {
                    blocking_reasons.push(format!("Selected preset '{pid}' was not found."));
                    Vec::new()
                }
            } else {
                blocking_reasons
                    .push("Select a saved preset to build a Preset execution plan.".to_string());
                Vec::new()
            }
        }
    };

    let mut selected_steps: Vec<PlannedOperationStep> = Vec::new();
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();

    for op_id in candidate_ids {
        if !seen_ids.insert(op_id.clone()) {
            continue;
        }
        let Some(cap) = cap_map.get(op_id.as_str()) else {
            rejected.push(RejectedOperationItem {
                operation_id: op_id.clone(),
                name: op_id,
                reason:
                    "Operation is not declared by the connected REA engine capability registry."
                        .to_string(),
            });
            continue;
        };

        if !cap.supported_in_phase4 || cap.execution_mode != CapabilityExecutionMode::ReadOnly {
            rejected.push(RejectedOperationItem {
                operation_id: cap.id.clone(),
                name: cap.name.clone(),
                reason: cap.unavailable_reason.clone().unwrap_or_else(|| {
                    "Gated operation is deferred to Phase 5 and cannot run in Phase 4.".to_string()
                }),
            });
            continue;
        }

        if cap.requires_target && target_path.is_none() {
            rejected.push(RejectedOperationItem {
                operation_id: cap.id.clone(),
                name: cap.name.clone(),
                reason: "Requires a validated project file or folder target.".to_string(),
            });
            continue;
        }

        if cap.requires_target && !cap.supported_input_kinds.is_empty() {
            if let Some(ref kind) = req.target_input_kind {
                if !cap.supported_input_kinds.iter().any(|k| k == kind) {
                    rejected.push(RejectedOperationItem {
                        operation_id: cap.id.clone(),
                        name: cap.name.clone(),
                        reason: format!(
                            "Input type '{kind}' is not compatible with {} (expects: {}).",
                            cap.name,
                            cap.supported_input_kinds.join(", ")
                        ),
                    });
                    continue;
                }
            }
        }

        if !cap.available_now {
            warnings.push(format!(
                "{} is currently unavailable: {}",
                cap.name,
                cap.unavailable_reason
                    .as_deref()
                    .unwrap_or("Engine offline")
            ));
        }

        selected_steps.push(PlannedOperationStep {
            operation_id: cap.id.clone(),
            name: cap.name.clone(),
            category: cap.category.clone(),
            rea_subcommand: cap.rea_subcommand.clone(),
            execution_mode: cap.execution_mode.clone(),
            requires_target: cap.requires_target,
            expected_outputs: cap.expected_outputs.clone(),
            required_tools: cap.required_tools.clone(),
            dependencies: cap.dependencies.clone(),
        });
    }

    let mut req_tools = BTreeSet::new();
    let mut avail_tools = BTreeSet::new();
    let mut missing_deps = BTreeSet::new();
    let mut expected_outputs = Vec::new();
    let mut permissions = BTreeSet::new();
    let mut isolations = BTreeSet::new();
    let mut exec_deps = BTreeSet::new();

    for step in &selected_steps {
        if let Some(cap) = cap_map.get(step.operation_id.as_str()) {
            for t in &cap.required_tools {
                req_tools.insert(t.clone());
            }
            for t in &cap.available_tools {
                avail_tools.insert(t.clone());
            }
            for t in &cap.missing_tools {
                missing_deps.insert(t.clone());
            }
            for o in &cap.expected_outputs {
                if !expected_outputs.contains(o) {
                    expected_outputs.push(o.clone());
                }
            }
            for p in &cap.required_permissions {
                permissions.insert(p.clone());
            }
            for iso in &cap.isolation_requirements {
                isolations.insert(iso.clone());
            }
            for dep in &cap.dependencies {
                exec_deps.insert(dep.clone());
            }
        }
    }

    if !engine_online {
        blocking_reasons.push(
            "REA Autopilot engine is offline. Run 'Check Engine Health' or disable Offline-Only mode before executing."
                .to_string(),
        );
    }

    if selected_steps.is_empty() {
        blocking_reasons.push(
            "No runnable read-only operations are selected for the current target and mode."
                .to_string(),
        );
    }

    let can_execute_now = blocking_reasons.is_empty() && !selected_steps.is_empty();

    OperationPlan {
        plan_id: format!(
            "PLAN-{}",
            Uuid::new_v4().simple().to_string()[..8].to_uppercase()
        ),
        generated_at: Utc::now(),
        mode: req.mode.clone(),
        preset_name,
        project_id: req.project_id.clone(),
        project_name: req.project_name.clone(),
        target_path,
        target_wsl_path,
        target_input_kind: req.target_input_kind.clone(),
        selected_operations: selected_steps,
        rejected_operations: rejected,
        required_tools: req_tools.into_iter().collect(),
        available_tools: avail_tools.into_iter().collect(),
        missing_dependencies: missing_deps.into_iter().collect(),
        expected_outputs,
        required_permissions: permissions.into_iter().collect(),
        isolation_requirements: isolations.into_iter().collect(),
        execution_dependencies: exec_deps.into_iter().collect(),
        estimated_resource_usage:
            "Lightweight read-only WSL2 CLI inspection (CPU/IO bounded, <64 MB RAM, zero binary execution)."
                .to_string(),
        can_execute_now,
        blocking_reasons,
        warnings,
    }
}

pub fn compute_dedup_key(req: &ExecuteReadOnlyRequest) -> String {
    let mut ops = req.operation_ids.clone();
    ops.sort();
    ops.dedup();
    format!(
        "{}|{}|{}",
        req.project_id.as_deref().unwrap_or("none"),
        req.target_path.as_deref().unwrap_or("none").to_lowercase(),
        ops.join(",")
    )
}

/// Executes ONLY whitelisted Phase 4 read-only REA operations via fixed-argv WSL2 bridge.
/// Emits ordered sequence-numbered events and checks cooperative cancellation at every step.
pub fn execute_readonly_operations<F>(
    req: &ExecuteReadOnlyRequest,
    settings: &AppSettings,
    health: &EngineHealthReport,
    cancel: &Arc<AtomicBool>,
    mut emit_event: F,
) -> Result<EngineRunRecord, AppErrorPayload>
where
    F: FnMut(EngineRunEvent),
{
    if settings.engine.engine_mode == "offline-only"
        || health.status.state != EngineConnectionState::ConnectedReadOnly
    {
        return Err(AppErrorPayload::new(
            "ENGINE_OFFLINE",
            "Cannot execute operations while REA Autopilot is offline.",
            format!("Engine state is {:?}.", health.status.state),
            "Click 'Check Engine Health' to reconnect, or continue browsing saved reports in Offline Mode.",
            true,
        ));
    }

    if req.operation_ids.is_empty() {
        return Err(AppErrorPayload::new(
            "ENGINE_NO_OPERATIONS",
            "Select at least one supported read-only operation before running.",
            "Empty operation_ids list supplied.",
            "Choose a Recommended, Custom, or Preset operation set.",
            false,
        ));
    }

    // Strictly enforce read-only allowlist — never allow unverified or gated Phase 5 operations!
    for op_id in &req.operation_ids {
        if !READ_ONLY_OPERATION_IDS.contains(&op_id.as_str()) {
            return Err(AppErrorPayload::new(
                "ENGINE_OPERATION_NOT_PERMITTED",
                format!("Operation '{op_id}' is not enabled for Phase 4 read-only execution."),
                format!("Rejected non-allowlisted or gated operation ID: {op_id}"),
                "Only verified read-only inspection operations can run in Phase 4. Gated analysis and sandbox workflows activate in Phase 5.",
                false,
            ));
        }
    }

    let distro = validate_wsl_distro_name(&health.wsl_distro)?;
    let controller_path =
        validate_wsl_posix_path(&health.resolved_controller_path, "REA Controller Path")?;
    let engine_path = match health.resolved_engine_path.as_deref() {
        Some(p) => Some(validate_wsl_posix_path(p, "REA Engine Path")?),
        None => None,
    };

    let target_win = req
        .target_path
        .as_deref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let target_wsl = match target_win.as_deref() {
        Some(wp) => Some(win_to_wsl_path(wp)?),
        None => None,
    };

    let timeout_ms = (settings.engine.request_timeout_secs.clamp(5, 300) as u64) * 1000;
    let run_id = format!(
        "RUN-{}",
        Uuid::new_v4().simple().to_string()[..10].to_uppercase()
    );
    let correlation_id = make_correlation_id();
    let dedup_key = compute_dedup_key(req);
    let run_started_at = Utc::now();
    let run_clock = Instant::now();
    let mut seq: u64 = 0;

    let mut next_event =
        |op_id: Option<&str>, op_name: Option<&str>, status: EngineStepStatus, msg: String| {
            seq += 1;
            emit_event(EngineRunEvent {
                seq,
                event_id: format!("{run_id}-{seq:03}"),
                run_id: run_id.clone(),
                correlation_id: correlation_id.clone(),
                operation_id: op_id.map(|s| s.to_string()),
                operation_name: op_name.map(|s| s.to_string()),
                status,
                message: msg,
                timestamp: Utc::now(),
            });
        };

    next_event(
        None,
        None,
        EngineStepStatus::Running,
        format!(
            "Starting controlled read-only workflow ({} step{}) via WSL2 '{distro}'.",
            req.operation_ids.len(),
            if req.operation_ids.len() == 1 {
                ""
            } else {
                "s"
            }
        ),
    );

    let mut steps: Vec<EngineStepResult> = Vec::new();
    let mut any_failed = false;
    let mut was_cancelled = false;

    for (idx, op_id) in req.operation_ids.iter().enumerate() {
        let (op_name, subcmd_label, needs_target, needs_engine_script) = match op_id.as_str() {
            "rea_controller_validate_path" => (
                "Controller Path Policy Validation",
                "controller.py validate-path",
                true,
                false,
            ),
            "rea_classify" => (
                "PE Binary Classification",
                "rea_autopilot.py classify",
                true,
                true,
            ),
            "rea_discover" => (
                "Application Discovery",
                "rea_autopilot.py discover",
                true,
                true,
            ),
            "rea_inventory" => (
                "PE Dependency Graph & Inventory",
                "rea_autopilot.py inventory",
                true,
                true,
            ),
            "rea_adapters_status" => (
                "V2 Adapter Diagnostics Probe",
                "rea_autopilot.py adapters-status",
                false,
                true,
            ),
            "rea_toolchains" => (
                "Toolchain Audit",
                "rea_autopilot.py toolchains",
                false,
                true,
            ),
            _ => unreachable!("Allowlist checked above"),
        };

        let step_started = Utc::now();
        let step_clock = Instant::now();

        if cancel.load(Ordering::Relaxed) {
            was_cancelled = true;
            next_event(
                Some(op_id),
                Some(op_name),
                EngineStepStatus::Cancelled,
                format!("Skipped '{op_name}' due to user cancellation."),
            );
            steps.push(EngineStepResult {
                step_index: idx,
                operation_id: op_id.clone(),
                operation_name: op_name.to_string(),
                rea_subcommand: subcmd_label.to_string(),
                status: EngineStepStatus::Cancelled,
                started_at: step_started,
                finished_at: Utc::now(),
                duration_ms: 0,
                exit_code: None,
                summary: "Cancelled before execution.".to_string(),
                output_json: None,
                raw_stdout: None,
                stderr_excerpt: None,
                error_message: Some("Cancelled by user.".to_string()),
            });
            continue;
        }

        if needs_target && (target_win.is_none() || target_wsl.is_none()) {
            any_failed = true;
            let msg = "Target path is required for this operation.".to_string();
            next_event(
                Some(op_id),
                Some(op_name),
                EngineStepStatus::Failed,
                msg.clone(),
            );
            steps.push(EngineStepResult {
                step_index: idx,
                operation_id: op_id.clone(),
                operation_name: op_name.to_string(),
                rea_subcommand: subcmd_label.to_string(),
                status: EngineStepStatus::Failed,
                started_at: step_started,
                finished_at: Utc::now(),
                duration_ms: 0,
                exit_code: None,
                summary: msg.clone(),
                output_json: None,
                raw_stdout: None,
                stderr_excerpt: None,
                error_message: Some(msg),
            });
            continue;
        }

        if needs_engine_script && engine_path.is_none() {
            any_failed = true;
            let msg = "REA Autopilot V2 script path was not resolved.".to_string();
            next_event(
                Some(op_id),
                Some(op_name),
                EngineStepStatus::Failed,
                msg.clone(),
            );
            steps.push(EngineStepResult {
                step_index: idx,
                operation_id: op_id.clone(),
                operation_name: op_name.to_string(),
                rea_subcommand: subcmd_label.to_string(),
                status: EngineStepStatus::Failed,
                started_at: step_started,
                finished_at: Utc::now(),
                duration_ms: 0,
                exit_code: None,
                summary: msg.clone(),
                output_json: None,
                raw_stdout: None,
                stderr_excerpt: None,
                error_message: Some(msg),
            });
            continue;
        }

        next_event(
            Some(op_id),
            Some(op_name),
            EngineStepStatus::Running,
            format!("Running {op_name} ({subcmd_label})..."),
        );

        let ep = engine_path.as_deref().unwrap_or("");
        let win_p = target_win.as_deref().unwrap_or("");
        let wsl_p = target_wsl.as_deref().unwrap_or("");

        let argv: Vec<&str> = match op_id.as_str() {
            "rea_controller_validate_path" => vec![
                "-d",
                &distro,
                "--exec",
                "python3",
                &controller_path,
                "validate-path",
                "--path",
                win_p,
            ],
            "rea_classify" => vec![
                "-d", &distro, "--exec", "python3", ep, "classify", "--target", wsl_p,
            ],
            "rea_discover" => vec![
                "-d", &distro, "--exec", "python3", ep, "discover", "--target", wsl_p,
            ],
            "rea_inventory" => vec![
                "-d",
                &distro,
                "--exec",
                "python3",
                ep,
                "inventory",
                "--target",
                wsl_p,
            ],
            "rea_adapters_status" => {
                vec!["-d", &distro, "--exec", "python3", ep, "adapters-status"]
            }
            "rea_toolchains" => vec!["-d", &distro, "--exec", "python3", ep, "toolchains"],
            _ => unreachable!(),
        };

        let exec = run_fixed_argv_cancellable("wsl.exe", &argv, None, timeout_ms, cancel)?;
        let elapsed_ms = step_clock.elapsed().as_millis() as u64;
        let finished = Utc::now();

        if exec.cancelled {
            was_cancelled = true;
            next_event(
                Some(op_id),
                Some(op_name),
                EngineStepStatus::Cancelled,
                format!("Cancelled '{op_name}' after {elapsed_ms} ms."),
            );
            steps.push(EngineStepResult {
                step_index: idx,
                operation_id: op_id.clone(),
                operation_name: op_name.to_string(),
                rea_subcommand: subcmd_label.to_string(),
                status: EngineStepStatus::Cancelled,
                started_at: step_started,
                finished_at: finished,
                duration_ms: elapsed_ms,
                exit_code: exec.exit_code,
                summary: "Terminated cleanly by cancellation request.".to_string(),
                output_json: None,
                raw_stdout: None,
                stderr_excerpt: non_empty_trimmed(&exec.stderr, 400),
                error_message: Some("Cancelled by user.".to_string()),
            });
            continue;
        }

        if exec.timed_out {
            any_failed = true;
            let err_msg = format!("Operation timed out after {}s.", timeout_ms / 1000);
            next_event(
                Some(op_id),
                Some(op_name),
                EngineStepStatus::Failed,
                format!("{op_name}: {err_msg}"),
            );
            steps.push(EngineStepResult {
                step_index: idx,
                operation_id: op_id.clone(),
                operation_name: op_name.to_string(),
                rea_subcommand: subcmd_label.to_string(),
                status: EngineStepStatus::Failed,
                started_at: step_started,
                finished_at: finished,
                duration_ms: elapsed_ms,
                exit_code: exec.exit_code,
                summary: err_msg.clone(),
                output_json: None,
                raw_stdout: non_empty_trimmed(&exec.stdout, 2_000),
                stderr_excerpt: non_empty_trimmed(&exec.stderr, 800),
                error_message: Some(err_msg),
            });
            continue;
        }

        let parsed_json = serde_json::from_str::<serde_json::Value>(exec.stdout.trim()).ok();

        if exec.success {
            let summary = summarize_step_output(op_id, parsed_json.as_ref(), &exec.stdout);
            next_event(
                Some(op_id),
                Some(op_name),
                EngineStepStatus::Completed,
                format!("{op_name} completed in {elapsed_ms} ms — {summary}"),
            );
            steps.push(EngineStepResult {
                step_index: idx,
                operation_id: op_id.clone(),
                operation_name: op_name.to_string(),
                rea_subcommand: subcmd_label.to_string(),
                status: EngineStepStatus::Completed,
                started_at: step_started,
                finished_at: finished,
                duration_ms: elapsed_ms,
                exit_code: exec.exit_code,
                summary,
                output_json: parsed_json,
                raw_stdout: if exec.stdout.len() <= 32_768 {
                    Some(exec.stdout)
                } else {
                    Some(format!("{}...\n[truncated]", &exec.stdout[..32_768]))
                },
                stderr_excerpt: non_empty_trimmed(&exec.stderr, 800),
                error_message: None,
            });
        } else {
            any_failed = true;
            let err_msg = non_empty_trimmed(&exec.stderr, 400)
                .or_else(|| non_empty_trimmed(&exec.stdout, 400))
                .unwrap_or_else(|| format!("Exited with status {:?}.", exec.exit_code));
            next_event(
                Some(op_id),
                Some(op_name),
                EngineStepStatus::Failed,
                format!("{op_name} failed: {err_msg}"),
            );
            steps.push(EngineStepResult {
                step_index: idx,
                operation_id: op_id.clone(),
                operation_name: op_name.to_string(),
                rea_subcommand: subcmd_label.to_string(),
                status: EngineStepStatus::Failed,
                started_at: step_started,
                finished_at: finished,
                duration_ms: elapsed_ms,
                exit_code: exec.exit_code,
                summary: format!("Failed (exit {:?}).", exec.exit_code),
                output_json: parsed_json,
                raw_stdout: non_empty_trimmed(&exec.stdout, 4_000),
                stderr_excerpt: non_empty_trimmed(&exec.stderr, 1_000),
                error_message: Some(err_msg),
            });
        }
    }

    let final_status = if was_cancelled {
        EngineStepStatus::Cancelled
    } else if any_failed {
        EngineStepStatus::Failed
    } else {
        EngineStepStatus::Completed
    };

    let completed_count = steps
        .iter()
        .filter(|s| s.status == EngineStepStatus::Completed)
        .count();
    let total_duration_ms = run_clock.elapsed().as_millis() as u64;
    let summary = format!(
        "{completed_count}/{} read-only operation{} completed in {total_duration_ms} ms.",
        steps.len(),
        if steps.len() == 1 { "" } else { "s" }
    );

    next_event(None, None, final_status.clone(), summary.clone());

    Ok(EngineRunRecord {
        run_id,
        correlation_id,
        dedup_key,
        project_id: req.project_id.clone(),
        project_name: req.project_name.clone(),
        target_path: target_win,
        mode: req.mode.clone(),
        preset_name: req.preset_name.clone(),
        status: final_status,
        started_at: run_started_at,
        finished_at: Some(Utc::now()),
        duration_ms: total_duration_ms,
        steps,
        summary,
        error_message: if any_failed {
            Some("One or more read-only operations reported an error.".to_string())
        } else if was_cancelled {
            Some("Run was cancelled before all steps finished.".to_string())
        } else {
            None
        },
        saved_report_path: None,
    })
}

fn summarize_step_output(op_id: &str, json: Option<&serde_json::Value>, raw: &str) -> String {
    let Some(val) = json else {
        return format!("Output received ({} bytes).", raw.len());
    };
    match op_id {
        "rea_controller_validate_path" => {
            let valid = val.get("valid").and_then(|v| v.as_bool()).unwrap_or(false);
            let reason = val
                .get("reason")
                .and_then(|v| v.as_str())
                .unwrap_or("Completed");
            format!(
                "Path policy {}: {}",
                if valid { "ACCEPTED" } else { "REJECTED" },
                reason
            )
        }
        "rea_classify" => {
            let app_type = val
                .get("app_type")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            let arch = val
                .get("architecture")
                .and_then(|v| v.as_str())
                .unwrap_or("n/a");
            let exports = val
                .get("exports")
                .and_then(|v| v.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            let imports = val
                .get("imports")
                .and_then(|v| v.as_array())
                .map(|a| a.len())
                .unwrap_or(0);
            format!("{app_type} ({arch}) — {exports} export(s), {imports} import(s)")
        }
        "rea_discover" => {
            let inv = val.get("inventory").unwrap_or(val);
            let files = inv.get("file_count").and_then(|v| v.as_u64()).unwrap_or(0);
            let pes = inv.get("pe_count").and_then(|v| v.as_u64()).unwrap_or(0);
            let app_type = inv
                .get("overall_app_type")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown");
            format!("Discovered {files} file(s), {pes} PE(s) ({app_type})")
        }
        "rea_inventory" => {
            let files = val.get("file_count").and_then(|v| v.as_u64()).unwrap_or(0);
            let deps = val
                .get("dependency_graph")
                .and_then(|v| v.as_object())
                .map(|m| m.len())
                .unwrap_or(0);
            format!("Inventoried {files} file(s), {deps} PE dependency node(s)")
        }
        "rea_adapters_status" => {
            if let Some(obj) = val.as_object() {
                let ok = obj
                    .values()
                    .filter(|v| {
                        v.get("available")
                            .and_then(|b| b.as_bool())
                            .unwrap_or(false)
                    })
                    .count();
                format!("{ok}/{} V2 adapters available", obj.len())
            } else {
                "Adapter diagnostics collected".to_string()
            }
        }
        "rea_toolchains" => {
            let wsl_ok = val
                .get("wsl")
                .and_then(|v| v.as_object())
                .map(|m| m.values().filter(|b| b.as_bool().unwrap_or(false)).count())
                .unwrap_or(0);
            format!("{wsl_ok} WSL compiler/runtime tool(s) verified active")
        }
        _ => "Read-only output captured.".to_string(),
    }
}

fn non_empty_trimmed(s: &str, max_chars: usize) -> Option<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(max_chars).collect())
    }
}

// --- Existing REA Artifact & Report Viewing (Read-Only, Offline-Capable) ---

fn allowed_windows_artifact_roots(settings: &AppSettings) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let configured = settings.workspace.artifacts_root.trim();
    if !configured.is_empty() {
        let p = PathBuf::from(configured);
        if p.is_dir() {
            roots.push(p);
        }
    }
    let sandbox_default = PathBuf::from(r"D:\REA-Sandbox");
    if sandbox_default.is_dir()
        && !roots.iter().any(|r| {
            r.to_string_lossy()
                .eq_ignore_ascii_case(&sandbox_default.to_string_lossy())
        })
    {
        roots.push(sandbox_default);
    }
    roots
}

fn is_safe_artifact_file(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    if name.eq_ignore_ascii_case("Makefile") || name.eq_ignore_ascii_case("CHECKSUMS.txt") {
        return true;
    }
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| SAFE_TEXT_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn format_from_filename(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".json") || lower.ends_with(".jsonl") {
        "json".to_string()
    } else if lower.ends_with(".md") {
        "markdown".to_string()
    } else if lower.ends_with(".log") {
        "log".to_string()
    } else if lower.ends_with(".c")
        || lower.ends_with(".h")
        || lower.ends_with(".ps1")
        || lower == "makefile"
    {
        "source".to_string()
    } else {
        "text".to_string()
    }
}

pub fn list_existing_rea_artifacts(
    settings: &AppSettings,
    cached_health: Option<&EngineHealthReport>,
    persisted_runs: &[EngineRunRecord],
    cancel: &AtomicBool,
) -> ReaArtifactListResponse {
    let mut artifacts: Vec<ReaArtifactSummary> = Vec::new();
    let mut scanned_roots: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    // 1. Persisted Antibits Phase 4 Read-Only Runs (always readable offline!)
    for run in persisted_runs {
        artifacts.push(ReaArtifactSummary {
            id: format!("run::{}", run.run_id),
            title: format!(
                "{} — {}",
                run.run_id,
                run.project_name
                    .as_deref()
                    .or(run.target_path.as_deref())
                    .unwrap_or("Environment Audit")
            ),
            category: "Antibits Read-Only Run".to_string(),
            source: ReaArtifactSource::AntibitsRun,
            format: "json".to_string(),
            display_path: format!("SQLite engine_runs / {}", run.run_id),
            relative_group: format!("Antibits Runs ({:?})", run.status),
            size_bytes: serde_json::to_string(run)
                .map(|s| s.len() as u64)
                .unwrap_or(0),
            modified_at: Some(run.finished_at.unwrap_or(run.started_at).to_rfc3339()),
            readable_offline: true,
        });
    }

    // 2. Windows Sandbox / Artifacts Root (read-only, bounded, always readable offline!)
    for root in allowed_windows_artifact_roots(settings) {
        scanned_roots.push(root.to_string_lossy().to_string());
        let mut count = 0usize;
        collect_windows_artifacts_bounded(&root, &root, 0, 4, &mut count, &mut artifacts);
    }

    // 3. WSL REA Autopilot existing reports/artifacts (when not in offline-only mode)
    let mut wsl_online = false;
    if settings.engine.engine_mode == "offline-only" {
        notes.push(
            "Offline-Only mode active: displaying Windows sandbox reports and locally persisted Antibits run reports."
                .to_string(),
        );
    } else if let Ok(distro) =
        validate_wsl_distro_name(if settings.engine.wsl_distro.trim().is_empty() {
            "Ubuntu"
        } else {
            settings.engine.wsl_distro.trim()
        })
    {
        let autopilot_root = cached_health
            .and_then(|h| h.resolved_autopilot_root.clone())
            .or_else(|| {
                let (_, _, root, _) = resolve_engine_paths(settings, None, &distro, 8_000, cancel);
                root
            });

        if let Some(root_str) = autopilot_root {
            if validate_wsl_posix_path(&root_str, "REA Autopilot Root").is_ok() {
                scanned_roots.push(format!("WSL:{distro}:{root_str}"));
                let py_list = r#"
import json, pathlib, sys, datetime
root = pathlib.Path(sys.argv[1]).resolve()
allowed_ext = {".json", ".md", ".txt", ".log", ".c", ".h", ".ps1", ".yaml", ".yml", ".jsonl"}
subfolders = ["jobs", "artifacts", "release_candidates", "phase_c/artifacts"]
items = []
for sub in subfolders:
    base = root / sub
    if not base.is_dir():
        continue
    for p in sorted(base.rglob("*")):
        if len(items) >= 200:
            break
        if not p.is_file() or p.is_symlink():
            continue
        rel = p.relative_to(root).as_posix()
        if "CMakeFiles/" in rel or "cmake_smoke_build/" in rel:
            continue
        name = p.name
        if p.suffix.lower() not in allowed_ext and name.lower() not in ("makefile", "checksums.txt"):
            continue
        try:
            st = p.stat()
            items.append({
                "path": str(p),
                "rel": rel,
                "name": name,
                "group": sub,
                "size": st.st_size,
                "mtime": datetime.datetime.fromtimestamp(st.st_mtime, datetime.timezone.utc).isoformat()
            })
        except OSError:
            pass
print(json.dumps(items))
"#;
                if let Ok(res) = run_fixed_argv_cancellable(
                    "wsl.exe",
                    &["-d", &distro, "--exec", "python3", "-", &root_str],
                    Some(py_list.as_bytes()),
                    12_000,
                    cancel,
                ) {
                    if res.success {
                        wsl_online = true;
                        #[derive(Deserialize)]
                        struct WslEntry {
                            path: String,
                            rel: String,
                            name: String,
                            group: String,
                            size: u64,
                            mtime: String,
                        }
                        if let Ok(entries) =
                            serde_json::from_str::<Vec<WslEntry>>(res.stdout.trim())
                        {
                            for e in entries.into_iter().take(MAX_WSL_ARTIFACTS) {
                                let category = match e.group.as_str() {
                                    "release_candidates" => "REA Release Candidate",
                                    "phase_c/artifacts" => "REA Phase C Evidence",
                                    "jobs" => "REA Job Report",
                                    _ => "REA Artifact",
                                };
                                artifacts.push(ReaArtifactSummary {
                                    id: format!("wsl::{}", e.path),
                                    title: e.name.clone(),
                                    category: category.to_string(),
                                    source: ReaArtifactSource::WslRea,
                                    format: format_from_filename(&e.name),
                                    display_path: format!("WSL:{distro}:{}", e.path),
                                    relative_group: e.rel,
                                    size_bytes: e.size,
                                    modified_at: Some(e.mtime),
                                    readable_offline: false,
                                });
                            }
                        }
                    } else {
                        notes.push(
                            "WSL2 REA artifact directories are currently unreachable; showing Windows and local SQLite reports."
                                .to_string(),
                        );
                    }
                }
            }
        }
    }

    ReaArtifactListResponse {
        artifacts,
        wsl_online,
        scanned_roots,
        notes,
    }
}

fn collect_windows_artifacts_bounded(
    root: &Path,
    dir: &Path,
    depth: usize,
    max_depth: usize,
    count: &mut usize,
    out: &mut Vec<ReaArtifactSummary>,
) {
    if depth > max_depth || *count >= MAX_WINDOWS_ARTIFACTS {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|x| x.path())).collect();
    entries.sort();

    for path in entries {
        if *count >= MAX_WINDOWS_ARTIFACTS {
            break;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if path.is_dir() {
            // Skip Tools and Input directories — only inspect report/run outputs
            if depth == 0
                && (name.eq_ignore_ascii_case("Tools") || name.eq_ignore_ascii_case("Input"))
            {
                continue;
            }
            collect_windows_artifacts_bounded(root, &path, depth + 1, max_depth, count, out);
        } else if path.is_file() && is_safe_artifact_file(&path) {
            let Ok(meta) = std::fs::metadata(&path) else {
                continue;
            };
            let rel = path
                .strip_prefix(root)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| name.clone());
            let mtime = meta.modified().ok().map(|st| {
                let dt: DateTime<Utc> = st.into();
                dt.to_rfc3339()
            });
            *count += 1;
            out.push(ReaArtifactSummary {
                id: format!("win::{}", path.to_string_lossy()),
                title: name.clone(),
                category: "Windows Sandbox Report".to_string(),
                source: ReaArtifactSource::WindowsSandbox,
                format: format_from_filename(&name),
                display_path: path.to_string_lossy().to_string(),
                relative_group: rel,
                size_bytes: meta.len(),
                modified_at: mtime,
                readable_offline: true,
            });
        }
    }
}

pub fn read_rea_artifact(
    artifact_id: &str,
    settings: &AppSettings,
    cached_health: Option<&EngineHealthReport>,
    persisted_run_lookup: impl Fn(&str) -> Result<Option<EngineRunRecord>, AppErrorPayload>,
    cancel: &AtomicBool,
) -> Result<ReaArtifactContent, AppErrorPayload> {
    if let Some(run_id) = artifact_id.strip_prefix("run::") {
        let run = persisted_run_lookup(run_id)?.ok_or_else(|| {
            AppErrorPayload::new(
                "ARTIFACT_RUN_NOT_FOUND",
                "The requested Antibits engine run report could not be found.",
                format!("No SQLite row for run_id={run_id}"),
                "Refresh the Reports list and try again.",
                false,
            )
        })?;
        let pretty = serde_json::to_string_pretty(&run).unwrap_or_else(|_| "{}".to_string());
        let highlights = vec![
            ("Run ID".to_string(), run.run_id.clone()),
            ("Correlation ID".to_string(), run.correlation_id.clone()),
            ("Status".to_string(), format!("{:?}", run.status)),
            ("Steps".to_string(), run.steps.len().to_string()),
            ("Duration".to_string(), format!("{} ms", run.duration_ms)),
            (
                "Target".to_string(),
                run.target_path
                    .clone()
                    .unwrap_or_else(|| "Engine Environment".to_string()),
            ),
        ];
        return Ok(ReaArtifactContent {
            id: artifact_id.to_string(),
            title: format!("{}.json", run.run_id),
            source: ReaArtifactSource::AntibitsRun,
            format: "json".to_string(),
            display_path: format!("SQLite engine_runs / {}", run.run_id),
            size_bytes: pretty.len() as u64,
            modified_at: Some(run.finished_at.unwrap_or(run.started_at).to_rfc3339()),
            content: pretty,
            truncated: false,
            read_only: true,
            untrusted_data_notice: UNTRUSTED_ARTIFACT_NOTICE.to_string(),
            highlights,
        });
    }

    if let Some(win_path_str) = artifact_id.strip_prefix("win::") {
        let req_path = PathBuf::from(win_path_str);
        let canonical = std::fs::canonicalize(&req_path).map_err(|err| {
            AppErrorPayload::new(
                "ARTIFACT_NOT_FOUND",
                "Could not locate the requested Windows report file.",
                format!("Failed canonicalizing '{win_path_str}': {err}"),
                "Refresh Reports to resync existing files.",
                false,
            )
        })?;

        let roots = allowed_windows_artifact_roots(settings);
        let inside_allowed = roots.iter().any(|r| {
            std::fs::canonicalize(r)
                .map(|cr| canonical.starts_with(&cr))
                .unwrap_or(false)
        });
        if !inside_allowed || !is_safe_artifact_file(&canonical) {
            return Err(AppErrorPayload::new(
                "ARTIFACT_ACCESS_DENIED",
                "Requested file is outside allowlisted read-only REA artifact directories.",
                format!("Blocked artifact read for '{}'", canonical.display()),
                "Only verified REA report and artifact files can be opened here.",
                false,
            ));
        }

        let meta = std::fs::metadata(&canonical).map_err(|err| {
            AppErrorPayload::new(
                "ARTIFACT_READ_FAILED",
                "Unable to inspect report metadata.",
                err.to_string(),
                "Verify file permissions and retry.",
                true,
            )
        })?;
        let mut file = std::fs::File::open(&canonical).map_err(|err| {
            AppErrorPayload::new(
                "ARTIFACT_READ_FAILED",
                "Unable to open report file for reading.",
                err.to_string(),
                "Check file permissions and retry.",
                true,
            )
        })?;
        let mut buf = Vec::new();
        std::io::Read::by_ref(&mut file)
            .take((MAX_ARTIFACT_PREVIEW_BYTES + 1) as u64)
            .read_to_end(&mut buf)
            .map_err(|err| {
                AppErrorPayload::new(
                    "ARTIFACT_READ_FAILED",
                    "Failed reading report contents.",
                    err.to_string(),
                    "Retry opening the artifact.",
                    true,
                )
            })?;
        let truncated = buf.len() > MAX_ARTIFACT_PREVIEW_BYTES;
        if truncated {
            buf.truncate(MAX_ARTIFACT_PREVIEW_BYTES);
        }
        let content = String::from_utf8_lossy(&buf)
            .trim_start_matches('\u{FEFF}')
            .to_string();
        let title = canonical
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "report".to_string());
        let format = format_from_filename(&title);
        let highlights = extract_artifact_highlights(&format, &content);
        let mtime = meta.modified().ok().map(|st| {
            let dt: DateTime<Utc> = st.into();
            dt.to_rfc3339()
        });
        return Ok(ReaArtifactContent {
            id: artifact_id.to_string(),
            title,
            source: ReaArtifactSource::WindowsSandbox,
            format,
            display_path: win_path_str.to_string(),
            size_bytes: meta.len(),
            modified_at: mtime,
            content,
            truncated,
            read_only: true,
            untrusted_data_notice: UNTRUSTED_ARTIFACT_NOTICE.to_string(),
            highlights,
        });
    }

    if let Some(wsl_path_str) = artifact_id.strip_prefix("wsl::") {
        if settings.engine.engine_mode == "offline-only" {
            return Err(AppErrorPayload::new(
                "ARTIFACT_WSL_OFFLINE",
                "WSL2 artifacts cannot be read while Offline-Only mode is active.",
                format!("Blocked WSL artifact read in offline mode: {wsl_path_str}"),
                "Switch to WSL2 Bridge mode in Settings -> Engine, or inspect Windows/Antibits reports.",
                false,
            ));
        }

        let validated = validate_wsl_posix_path(wsl_path_str, "WSL Artifact Path")?;
        let distro = validate_wsl_distro_name(if settings.engine.wsl_distro.trim().is_empty() {
            "Ubuntu"
        } else {
            settings.engine.wsl_distro.trim()
        })?;
        let autopilot_root = cached_health
            .and_then(|h| h.resolved_autopilot_root.clone())
            .or_else(|| {
                let (_, _, root, _) = resolve_engine_paths(settings, None, &distro, 8_000, cancel);
                root
            })
            .ok_or_else(|| {
                AppErrorPayload::new(
                    "ARTIFACT_ROOT_UNKNOWN",
                    "REA Autopilot root could not be resolved inside WSL2.",
                    "No resolved_autopilot_root available for boundary enforcement.",
                    "Run Check Engine Health first to verify the REA installation path.",
                    true,
                )
            })?;

        let py_read = r#"
import json, pathlib, sys, datetime
root = pathlib.Path(sys.argv[1]).resolve()
target = pathlib.Path(sys.argv[2]).resolve()
allowed_ext = {".json", ".md", ".txt", ".log", ".c", ".h", ".ps1", ".yaml", ".yml", ".jsonl"}
if not target.is_relative_to(root):
    print(json.dumps({"error": "outside_allowlisted_root"}))
    sys.exit(2)
if not target.is_file() or target.is_symlink():
    print(json.dumps({"error": "not_a_regular_file"}))
    sys.exit(3)
if target.suffix.lower() not in allowed_ext and target.name.lower() not in ("makefile", "checksums.txt"):
    print(json.dumps({"error": "unsupported_extension"}))
    sys.exit(4)
st = target.stat()
max_bytes = 262144
with target.open("rb") as f:
    raw = f.read(max_bytes + 1)
truncated = len(raw) > max_bytes
if truncated:
    raw = raw[:max_bytes]
text = raw.decode("utf-8", errors="replace").lstrip("\ufeff")
print(json.dumps({
    "title": target.name,
    "size": st.st_size,
    "mtime": datetime.datetime.fromtimestamp(st.st_mtime, datetime.timezone.utc).isoformat(),
    "truncated": truncated,
    "content": text
}))
"#;

        let res = run_fixed_argv_cancellable(
            "wsl.exe",
            &[
                "-d",
                &distro,
                "--exec",
                "python3",
                "-",
                &autopilot_root,
                &validated,
            ],
            Some(py_read.as_bytes()),
            12_000,
            cancel,
        )?;
        if !res.success {
            return Err(AppErrorPayload::new(
                "ARTIFACT_WSL_READ_FAILED",
                "Could not read the requested WSL REA artifact.",
                format!(
                    "exit={:?} stdout={} stderr={}",
                    res.exit_code,
                    res.stdout.trim(),
                    res.stderr.trim()
                ),
                "Verify WSL2 is running and the artifact still exists inside the REA autopilot directory.",
                true,
            ));
        }

        #[derive(Deserialize)]
        struct WslReadOut {
            title: String,
            size: u64,
            mtime: String,
            truncated: bool,
            content: String,
        }
        let parsed: WslReadOut = serde_json::from_str(res.stdout.trim()).map_err(|err| {
            AppErrorPayload::new(
                "ARTIFACT_PARSE_FAILED",
                "Failed decoding WSL artifact preview response.",
                err.to_string(),
                "Retry loading the artifact.",
                true,
            )
        })?;
        let format = format_from_filename(&parsed.title);
        let highlights = extract_artifact_highlights(&format, &parsed.content);
        return Ok(ReaArtifactContent {
            id: artifact_id.to_string(),
            title: parsed.title,
            source: ReaArtifactSource::WslRea,
            format,
            display_path: format!("WSL:{distro}:{validated}"),
            size_bytes: parsed.size,
            modified_at: Some(parsed.mtime),
            content: parsed.content,
            truncated: parsed.truncated,
            read_only: true,
            untrusted_data_notice: UNTRUSTED_ARTIFACT_NOTICE.to_string(),
            highlights,
        });
    }

    Err(AppErrorPayload::new(
        "ARTIFACT_ID_INVALID",
        "Unrecognized artifact identifier.",
        format!("Invalid artifact_id: '{artifact_id}'"),
        "Select a valid artifact from the Reports list.",
        false,
    ))
}

pub fn extract_artifact_highlights(format: &str, content: &str) -> Vec<(String, String)> {
    let mut highlights = Vec::new();
    if format != "json" {
        let lines = content.lines().count();
        highlights.push(("Format".to_string(), format.to_uppercase()));
        highlights.push(("Lines".to_string(), lines.to_string()));
        return highlights;
    }

    let Ok(val) = serde_json::from_str::<serde_json::Value>(content) else {
        return highlights;
    };
    let Some(obj) = val.as_object() else {
        return highlights;
    };

    for (key, label) in [
        ("job_id", "Job ID"),
        ("status", "Status"),
        ("overall_app_type", "App Type"),
        ("app_type", "App Type"),
        ("architecture", "Architecture"),
        ("functional_parity", "Functional Parity"),
        ("passed", "Passed"),
        ("schema_version", "Schema Version"),
        ("file_count", "File Count"),
        ("pe_count", "PE Count"),
        ("bundle_sha256", "Bundle SHA-256"),
    ] {
        if let Some(v) = obj.get(key) {
            let formatted = match v {
                serde_json::Value::String(s) => {
                    if s.len() > 24 {
                        format!("{}...", &s[..24])
                    } else {
                        s.clone()
                    }
                }
                serde_json::Value::Bool(b) => if *b { "Yes" } else { "No" }.to_string(),
                serde_json::Value::Number(n) => n.to_string(),
                _ => continue,
            };
            highlights.push((label.to_string(), formatted));
            if highlights.len() >= 6 {
                break;
            }
        }
    }

    highlights
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_online_health() -> EngineHealthReport {
        EngineHealthReport {
            status: EngineStatusSnapshot {
                state: EngineConnectionState::ConnectedReadOnly,
                engine_name: "REA Autopilot".to_string(),
                engine_version: Some("REA Autopilot V2 CLI".to_string()),
                bridge_protocol_version: ENGINE_BRIDGE_PROTOCOL_VERSION.to_string(),
                live_execution_enabled: true,
                offline_mode_available: true,
                summary: "Connected".to_string(),
            },
            checked_at: Utc::now(),
            latency_ms: 42,
            correlation_id: "AB-ENG-TEST01".to_string(),
            wsl_distro: "Ubuntu".to_string(),
            offline_forced_by_setting: false,
            resolved_controller_path: "/opt/rea-controller/controller.py".to_string(),
            resolved_engine_path: Some(
                "/home/test/rea-test/autopilot/engine/rea_autopilot.py".to_string(),
            ),
            resolved_autopilot_root: Some("/home/test/rea-test/autopilot".to_string()),
            controller: Some(ReaControllerStatus {
                service: "rea-controller".to_string(),
                mode: "read_only".to_string(),
                execution_allowed: false,
                approval_issuance_enabled: false,
                binary_execution_enabled: false,
                deployment_stage: "minimal".to_string(),
            }),
            adapters: vec![ReaAdapterHealth {
                id: "diec".to_string(),
                tool: "diec".to_string(),
                available: true,
                version: Some("die 4.0.0".to_string()),
                path: Some("/mnt/d/REA-Sandbox/Tools/DIE/diec.exe".to_string()),
                capabilities: vec!["packer_detection".to_string()],
                note: None,
            }],
            toolchains: None,
            privilege_boundary_notes: vec![],
            diagnostics: vec![],
        }
    }

    #[test]
    fn parses_real_controller_and_adapters_json() {
        let ctrl_json = r#"{
            "service": "rea-controller",
            "mode": "read_only",
            "execution_allowed": false,
            "approval_issuance_enabled": false,
            "binary_execution_enabled": false,
            "deployment_stage": "minimal"
        }"#;
        let ctrl = parse_controller_status_json(ctrl_json).unwrap();
        assert_eq!(ctrl.mode, "read_only");
        assert!(!ctrl.execution_allowed);

        let adapters_json = r#"{
            "diec": { "tool": "diec", "available": true, "version": "die 4.0.0", "capabilities": ["packer_detection"] },
            "cmake_ninja": { "tool": "cmake_ninja", "available": true, "cmake_version": "cmake version 4.2.3", "ninja_version": "1.13.2", "capabilities": ["ninja_generator"] }
        }"#;
        let parsed = parse_adapters_status_json(adapters_json).unwrap();
        assert_eq!(parsed.len(), 2);
        assert!(parsed.iter().all(|a| a.available));
    }

    #[test]
    fn planner_supports_recommended_custom_preset_and_rejects_gated_ops() {
        let health = sample_online_health();
        let caps = discover_capabilities_from_health(Some(&health));
        let presets = built_in_operation_presets();

        // Recommended for DLL selects 4 read-only ops and can execute
        let rec = build_operation_plan(
            &OperationPlanRequest {
                mode: OperationSelectionMode::Recommended,
                custom_operation_ids: vec![],
                preset_id: None,
                project_id: Some("p1".into()),
                project_name: Some("SampleDll".into()),
                target_path: Some(r"D:\REA-Sandbox\Input\original.dll".into()),
                target_input_kind: Some("library_dll".into()),
            },
            &caps,
            &presets,
            true,
        );
        assert!(rec.can_execute_now);
        assert_eq!(rec.selected_operations.len(), 4);
        assert_eq!(
            rec.target_wsl_path.as_deref(),
            Some("/mnt/d/REA-Sandbox/Input/original.dll")
        );

        // Custom selecting gated Phase 5 op refuses it honestly
        let custom = build_operation_plan(
            &OperationPlanRequest {
                mode: OperationSelectionMode::Custom,
                custom_operation_ids: vec![
                    "rea_classify".into(),
                    "rea_analyze_gated".into(),
                    "nonexistent_op".into(),
                ],
                preset_id: None,
                project_id: None,
                project_name: None,
                target_path: Some(r"D:\REA-Sandbox\Input\original.dll".into()),
                target_input_kind: Some("library_dll".into()),
            },
            &caps,
            &presets,
            true,
        );
        assert_eq!(custom.selected_operations.len(), 1);
        assert_eq!(custom.rejected_operations.len(), 2);

        // Offline engine blocks execution cleanly while still showing plan details
        let offline = build_operation_plan(
            &OperationPlanRequest {
                mode: OperationSelectionMode::Preset,
                custom_operation_ids: vec![],
                preset_id: Some("builtin-engine-env-audit".into()),
                project_id: None,
                project_name: None,
                target_path: None,
                target_input_kind: None,
            },
            &caps,
            &presets,
            false,
        );
        assert!(!offline.can_execute_now);
        assert_eq!(
            offline.preset_name.as_deref(),
            Some("Engine Adapters & Toolchain Audit")
        );
        assert!(!offline.blocking_reasons.is_empty());
    }

    #[test]
    fn offline_only_mode_skips_wsl_and_returns_disconnected() {
        let mut settings = AppSettings::default();
        settings.engine.engine_mode = "offline-only".to_string();
        let cancel = AtomicBool::new(false);
        let report = probe_engine_health(&settings, None, &cancel).unwrap();
        assert_eq!(report.status.state, EngineConnectionState::Disconnected);
        assert!(report.offline_forced_by_setting);
        assert!(report.status.offline_mode_available);
    }

    #[test]
    fn rejects_gated_or_arbitrary_operation_execution() {
        let settings = AppSettings::default();
        let health = sample_online_health();
        let cancel = Arc::new(AtomicBool::new(false));
        let req = ExecuteReadOnlyRequest {
            operation_ids: vec!["rea_analyze_gated".to_string()],
            mode: OperationSelectionMode::Custom,
            preset_name: None,
            project_id: None,
            project_name: None,
            target_path: Some(r"D:\REA-Sandbox\Input\original.dll".into()),
            target_input_kind: Some("library_dll".into()),
            attach_to_project_manifest: false,
            manifest_path: None,
        };
        let err =
            execute_readonly_operations(&req, &settings, &health, &cancel, |_| {}).unwrap_err();
        assert_eq!(err.code, "ENGINE_OPERATION_NOT_PERMITTED");
    }
}

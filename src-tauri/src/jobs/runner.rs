use crate::configuration::AppSettings;
use crate::diagnostics::AppErrorPayload;
use crate::engine::path_bridge::{
    validate_wsl_distro_name, validate_wsl_posix_path, win_to_wsl_path,
};
use crate::engine::types::{
    EngineHealthReport, EngineRunRecord, EngineStepResult, EngineStepStatus,
};
use crate::engine::wsl_bridge::{
    resolve_engine_paths, run_fixed_argv_cancellable, READ_ONLY_OPERATION_IDS,
};
use crate::jobs::types::{
    JobStageState, PipelineJobRecord, PipelineStageRecord, RawReaJobState, ReaWorkspaceCheckpoint,
    ReaWorkspaceStageInfo,
};
use chrono::Utc;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct ActiveJobControl {
    pub cancel: Arc<AtomicBool>,
    pub mark_interrupted: Arc<AtomicBool>,
}

impl Default for ActiveJobControl {
    fn default() -> Self {
        Self {
            cancel: Arc::new(AtomicBool::new(false)),
            mark_interrupted: Arc::new(AtomicBool::new(false)),
        }
    }
}

pub struct JobRuntimeController {
    active_jobs: Mutex<HashMap<String, ActiveJobControl>>,
}

impl Default for JobRuntimeController {
    fn default() -> Self {
        Self::new()
    }
}

impl JobRuntimeController {
    pub fn new() -> Self {
        Self {
            active_jobs: Mutex::new(HashMap::new()),
        }
    }

    pub fn register_active(&self, job_id: &str) -> ActiveJobControl {
        let ctrl = ActiveJobControl::default();
        if let Ok(mut guard) = self.active_jobs.lock() {
            guard.insert(job_id.to_string(), ctrl.clone());
        }
        ctrl
    }

    pub fn unregister(&self, job_id: &str) {
        if let Ok(mut guard) = self.active_jobs.lock() {
            guard.remove(job_id);
        }
    }

    pub fn request_stop(&self, job_id: &str, as_interrupted: bool) -> bool {
        if let Ok(guard) = self.active_jobs.lock() {
            if let Some(ctrl) = guard.get(job_id) {
                if as_interrupted {
                    ctrl.mark_interrupted.store(true, Ordering::Relaxed);
                }
                ctrl.cancel.store(true, Ordering::Relaxed);
                return true;
            }
        }
        false
    }

    pub fn stop_all(&self, as_interrupted: bool) -> Vec<String> {
        let mut affected = Vec::new();
        if let Ok(guard) = self.active_jobs.lock() {
            for (job_id, ctrl) in guard.iter() {
                if as_interrupted {
                    ctrl.mark_interrupted.store(true, Ordering::Relaxed);
                }
                ctrl.cancel.store(true, Ordering::Relaxed);
                affected.push(job_id.clone());
            }
        }
        affected
    }

    pub fn active_count(&self) -> usize {
        self.active_jobs.lock().map(|g| g.len()).unwrap_or(0)
    }
}

pub struct StageMetadata {
    pub stage_name: &'static str,
    pub category: &'static str,
    pub tool_in_use: &'static str,
    pub rea_subcommand: &'static str,
    pub needs_target: bool,
    pub needs_engine_script: bool,
    pub artifact_label: &'static str,
}

pub fn describe_stage_operation(op_id: &str) -> Option<StageMetadata> {
    match op_id {
        "rea_controller_validate_path" => Some(StageMetadata {
            stage_name: "Controller Path Policy Validation",
            category: "File Information",
            tool_in_use: "REA Controller (controller.py)",
            rea_subcommand: "controller.py validate-path --path <win_path>",
            needs_target: true,
            needs_engine_script: false,
            artifact_label: "Path Policy Decision JSON",
        }),
        "rea_classify" => Some(StageMetadata {
            stage_name: "PE Binary Classification",
            category: "File Information",
            tool_in_use: "REA Autopilot V2 (classify)",
            rea_subcommand: "rea_autopilot.py classify --target <wsl_path>",
            needs_target: true,
            needs_engine_script: true,
            artifact_label: "PE Classification JSON",
        }),
        "rea_discover" => Some(StageMetadata {
            stage_name: "Application Discovery & Provenance Scan",
            category: "Project Discovery",
            tool_in_use: "REA Autopilot V2 (discover)",
            rea_subcommand: "rea_autopilot.py discover --target <wsl_path>",
            needs_target: true,
            needs_engine_script: true,
            artifact_label: "Verified Discovery Inventory JSON",
        }),
        "rea_inventory" => Some(StageMetadata {
            stage_name: "PE Dependency Graph & Multi-File Inventory",
            category: "Dependency Inspection",
            tool_in_use: "REA Autopilot V2 (inventory)",
            rea_subcommand: "rea_autopilot.py inventory --target <wsl_path>",
            needs_target: true,
            needs_engine_script: true,
            artifact_label: "PE Dependency Graph JSON",
        }),
        "rea_adapters_status" => Some(StageMetadata {
            stage_name: "V2 Adapter Health & Capability Probe",
            category: "Report Generation",
            tool_in_use: "REA Autopilot V2 (adapters-status)",
            rea_subcommand: "rea_autopilot.py adapters-status",
            needs_target: false,
            needs_engine_script: true,
            artifact_label: "V2 Adapters Capability JSON",
        }),
        "rea_toolchains" => Some(StageMetadata {
            stage_name: "Compiler & Runtime Toolchain Audit",
            category: "Build Verification",
            tool_in_use: "REA Autopilot V2 (toolchains)",
            rea_subcommand: "rea_autopilot.py toolchains",
            needs_target: false,
            needs_engine_script: true,
            artifact_label: "Toolchain Audit JSON",
        }),
        _ => None,
    }
}

pub fn validate_pipeline_operation_ids(operation_ids: &[String]) -> Result<(), AppErrorPayload> {
    if operation_ids.is_empty() {
        return Err(AppErrorPayload::new(
            "JOB_NO_OPERATIONS",
            "Select at least one supported read-only operation before submitting a job.",
            "Empty operation_ids supplied to submit_pipeline_job.",
            "Choose a Recommended, Custom, or Preset operation set.",
            false,
        ));
    }
    for op_id in operation_ids {
        if !READ_ONLY_OPERATION_IDS.contains(&op_id.as_str()) {
            return Err(AppErrorPayload::new(
                "JOB_OPERATION_UNAVAILABLE",
                format!(
                    "Operation '{op_id}' is gated or unsupported by the active read-only REA engine policy."
                ),
                format!("Rejected non-allowlisted pipeline operation: {op_id}"),
                "Select verified read-only operations. Gated write/sandbox jobs require explicit REA controller write policy.",
                false,
            ));
        }
    }
    Ok(())
}

pub struct SingleStageOutcome {
    pub status: JobStageState,
    pub duration_ms: u64,
    pub exit_code: Option<i32>,
    pub message: String,
    pub failure_reason: Option<String>,
    pub recovery_actions: Vec<String>,
    pub generated_artifacts: Vec<String>,
    pub output_json: Option<serde_json::Value>,
    pub raw_stdout: Option<String>,
    pub stderr_excerpt: Option<String>,
}

/// Runs a single verified read-only pipeline stage via fixed-argv `wsl.exe --exec`
/// without invoking a shell interpreter and honoring cooperative cancellation + timeout.
pub fn run_single_stage(
    stage: &PipelineStageRecord,
    target_win: Option<&str>,
    settings: &AppSettings,
    health: &EngineHealthReport,
    ctrl: &ActiveJobControl,
) -> Result<SingleStageOutcome, AppErrorPayload> {
    let meta = describe_stage_operation(&stage.operation_id).ok_or_else(|| {
        AppErrorPayload::new(
            "STAGE_OP_UNKNOWN",
            format!("Unsupported stage operation '{}'.", stage.operation_id),
            format!("Unknown operation_id: {}", stage.operation_id),
            "Submit a supported operation from Execution Plan.",
            false,
        )
    })?;

    if ctrl.cancel.load(Ordering::Relaxed) {
        let interrupted = ctrl.mark_interrupted.load(Ordering::Relaxed);
        return Ok(SingleStageOutcome {
            status: if interrupted {
                JobStageState::Interrupted
            } else {
                JobStageState::Cancelled
            },
            duration_ms: 0,
            exit_code: None,
            message: if interrupted {
                "Marked interrupted with resumable checkpoint before stage started.".to_string()
            } else {
                "Cancelled before stage execution.".to_string()
            },
            failure_reason: Some(if interrupted {
                "Application close requested while job was active (checkpoint saved).".to_string()
            } else {
                "Stopped by user.".to_string()
            }),
            recovery_actions: vec![
                "Resume from Checkpoint".to_string(),
                "Retry Job".to_string(),
            ],
            generated_artifacts: Vec::new(),
            output_json: None,
            raw_stdout: None,
            stderr_excerpt: None,
        });
    }

    let distro = validate_wsl_distro_name(&health.wsl_distro)?;
    let controller_path =
        validate_wsl_posix_path(&health.resolved_controller_path, "REA Controller Path")?;
    let engine_path = match health.resolved_engine_path.as_deref() {
        Some(p) => Some(validate_wsl_posix_path(p, "REA Engine Path")?),
        None => None,
    };

    if meta.needs_engine_script && engine_path.is_none() {
        return Ok(SingleStageOutcome {
            status: JobStageState::Failed,
            duration_ms: 0,
            exit_code: None,
            message: "REA Autopilot V2 engine path could not be resolved.".to_string(),
            failure_reason: Some("REA Autopilot V2 script path missing.".to_string()),
            recovery_actions: vec![
                "Check Engine Health".to_string(),
                "Configure Engine Path in Settings".to_string(),
                "Retry Job".to_string(),
            ],
            generated_artifacts: Vec::new(),
            output_json: None,
            raw_stdout: None,
            stderr_excerpt: None,
        });
    }

    let target_wsl = match (meta.needs_target, target_win) {
        (true, Some(wp)) => Some(win_to_wsl_path(wp)?),
        (true, None) => {
            return Ok(SingleStageOutcome {
                status: JobStageState::Failed,
                duration_ms: 0,
                exit_code: None,
                message: "This stage requires a valid project file or folder target.".to_string(),
                failure_reason: Some("Missing target path.".to_string()),
                recovery_actions: vec!["Select Target Input & Retry".to_string()],
                generated_artifacts: Vec::new(),
                output_json: None,
                raw_stdout: None,
                stderr_excerpt: None,
            });
        }
        (false, _) => None,
    };

    let ep = engine_path.as_deref().unwrap_or("");
    let win_p = target_win.unwrap_or("");
    let wsl_p = target_wsl.as_deref().unwrap_or("");

    let argv: Vec<&str> = match stage.operation_id.as_str() {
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
        "rea_adapters_status" => vec!["-d", &distro, "--exec", "python3", ep, "adapters-status"],
        "rea_toolchains" => vec!["-d", &distro, "--exec", "python3", ep, "toolchains"],
        _ => unreachable!(),
    };

    let timeout_ms = (settings.engine.request_timeout_secs.clamp(5, 300) as u64) * 1000;
    let clock = Instant::now();
    let exec = run_fixed_argv_cancellable("wsl.exe", &argv, None, timeout_ms, &ctrl.cancel)?;
    let elapsed_ms = clock.elapsed().as_millis() as u64;

    if exec.cancelled {
        let interrupted = ctrl.mark_interrupted.load(Ordering::Relaxed);
        return Ok(SingleStageOutcome {
            status: if interrupted {
                JobStageState::Interrupted
            } else {
                JobStageState::Cancelled
            },
            duration_ms: elapsed_ms,
            exit_code: exec.exit_code,
            message: if interrupted {
                format!("Stage interrupted safely after {elapsed_ms} ms; checkpoint preserved.")
            } else {
                format!("Stage cancelled cleanly after {elapsed_ms} ms.")
            },
            failure_reason: Some(if interrupted {
                "Interrupted safely during application close.".to_string()
            } else {
                "Stopped by user.".to_string()
            }),
            recovery_actions: vec![
                "Resume from Checkpoint".to_string(),
                "Retry Job".to_string(),
            ],
            generated_artifacts: Vec::new(),
            output_json: None,
            raw_stdout: None,
            stderr_excerpt: trim_opt(&exec.stderr, 400),
        });
    }

    if exec.timed_out {
        return Ok(SingleStageOutcome {
            status: JobStageState::Failed,
            duration_ms: elapsed_ms,
            exit_code: exec.exit_code,
            message: format!("Timed out after {}s.", timeout_ms / 1000),
            failure_reason: Some(format!(
                "Subprocess exceeded configured timeout of {} seconds.",
                timeout_ms / 1000
            )),
            recovery_actions: vec![
                "Increase Request Timeout in Settings -> Engine".to_string(),
                "Resume from Checkpoint".to_string(),
                "Retry Job".to_string(),
            ],
            generated_artifacts: Vec::new(),
            output_json: None,
            raw_stdout: trim_opt(&exec.stdout, 2_000),
            stderr_excerpt: trim_opt(&exec.stderr, 800),
        });
    }

    let parsed_json = serde_json::from_str::<serde_json::Value>(exec.stdout.trim()).ok();

    if exec.success {
        let msg = summarize_stage_json(&stage.operation_id, parsed_json.as_ref(), &exec.stdout);
        Ok(SingleStageOutcome {
            status: JobStageState::Completed,
            duration_ms: elapsed_ms,
            exit_code: exec.exit_code,
            message: msg,
            failure_reason: None,
            recovery_actions: Vec::new(),
            generated_artifacts: vec![meta.artifact_label.to_string()],
            output_json: parsed_json,
            raw_stdout: if exec.stdout.len() <= 32_768 {
                Some(exec.stdout)
            } else {
                Some(format!("{}...\n[truncated]", &exec.stdout[..32_768]))
            },
            stderr_excerpt: trim_opt(&exec.stderr, 800),
        })
    } else {
        let err_detail = trim_opt(&exec.stderr, 400)
            .or_else(|| trim_opt(&exec.stdout, 400))
            .unwrap_or_else(|| format!("Exited with code {:?}.", exec.exit_code));
        Ok(SingleStageOutcome {
            status: JobStageState::Failed,
            duration_ms: elapsed_ms,
            exit_code: exec.exit_code,
            message: format!("Stage failed (exit {:?}).", exec.exit_code),
            failure_reason: Some(err_detail),
            recovery_actions: vec![
                "Check Engine Health".to_string(),
                "Resume from Checkpoint".to_string(),
                "Retry Job".to_string(),
            ],
            generated_artifacts: Vec::new(),
            output_json: parsed_json,
            raw_stdout: trim_opt(&exec.stdout, 4_000),
            stderr_excerpt: trim_opt(&exec.stderr, 1_000),
        })
    }
}

fn summarize_stage_json(op_id: &str, json: Option<&serde_json::Value>, raw: &str) -> String {
    let Some(val) = json else {
        return format!("Captured {} bytes of structured output.", raw.len());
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
                "Adapter diagnostics verified".to_string()
            }
        }
        "rea_toolchains" => {
            let wsl_ok = val
                .get("wsl")
                .and_then(|v| v.as_object())
                .map(|m| m.values().filter(|b| b.as_bool().unwrap_or(false)).count())
                .unwrap_or(0);
            format!("{wsl_ok} WSL compiler/runtime tool(s) active")
        }
        _ => "Stage completed.".to_string(),
    }
}

fn trim_opt(s: &str, max_chars: usize) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.chars().take(max_chars).collect())
    }
}

/// Converts a completed/terminated PipelineJobRecord into a compatible EngineRunRecord
/// so its structured report is immediately viewable & exportable in ReportsView (`run::<job_id>`).
pub fn job_to_engine_run_record(job: &PipelineJobRecord) -> EngineRunRecord {
    let status = match job.status {
        JobStageState::Completed => EngineStepStatus::Completed,
        JobStageState::Cancelled | JobStageState::Interrupted => EngineStepStatus::Cancelled,
        JobStageState::Failed | JobStageState::Unavailable => EngineStepStatus::Failed,
        JobStageState::Running | JobStageState::Queued => EngineStepStatus::Running,
        _ => EngineStepStatus::Pending,
    };

    let steps: Vec<EngineStepResult> = job
        .stages
        .iter()
        .map(|s| EngineStepResult {
            step_index: s.stage_index,
            operation_id: s.operation_id.clone(),
            operation_name: s.stage_name.clone(),
            rea_subcommand: s.rea_subcommand.clone(),
            status: match s.status {
                JobStageState::Completed => EngineStepStatus::Completed,
                JobStageState::Skipped => EngineStepStatus::Skipped,
                JobStageState::Cancelled | JobStageState::Interrupted => {
                    EngineStepStatus::Cancelled
                }
                JobStageState::Failed | JobStageState::Unavailable => EngineStepStatus::Failed,
                JobStageState::Running | JobStageState::Queued => EngineStepStatus::Running,
                _ => EngineStepStatus::Pending,
            },
            started_at: s.started_at.unwrap_or(job.created_at),
            finished_at: s.finished_at.unwrap_or_else(Utc::now),
            duration_ms: s.duration_ms,
            exit_code: s.exit_code,
            summary: s.message.clone(),
            output_json: s.output_json.clone(),
            raw_stdout: s.raw_stdout.clone(),
            stderr_excerpt: s.stderr_excerpt.clone(),
            error_message: s.failure_reason.clone(),
        })
        .collect();

    EngineRunRecord {
        run_id: job.job_id.clone(),
        correlation_id: job.correlation_id.clone(),
        dedup_key: job.dedup_key.clone(),
        project_id: job.project_id.clone(),
        project_name: job.project_name.clone(),
        target_path: job.target_path.clone(),
        mode: job.mode.clone(),
        preset_name: job.preset_name.clone(),
        status,
        started_at: job.started_at.unwrap_or(job.created_at),
        finished_at: job.finished_at,
        duration_ms: job.duration_ms,
        steps,
        summary: format!(
            "{}/{} pipeline stage{} completed ({:?}) in {} ms.",
            job.completed_stages,
            job.total_stages,
            if job.total_stages == 1 { "" } else { "s" },
            job.status,
            job.duration_ms
        ),
        error_message: job.failure_reason.clone(),
        saved_report_path: job.saved_report_path.clone(),
    }
}

/// Inspects real existing REA Autopilot workspace `job_state.json` checkpoints via
/// read-only `rea_autopilot.py status --workspace <ws_dir>` (never modifies REA!).
pub fn inspect_rea_workspace_checkpoints(
    settings: &AppSettings,
    cached_health: Option<&EngineHealthReport>,
    cancel: &AtomicBool,
) -> (Vec<ReaWorkspaceCheckpoint>, bool, Vec<String>) {
    let mut notes = Vec::new();
    if settings.engine.engine_mode == "offline-only" {
        notes.push(
            "Offline-Only mode active: showing locally persisted Antibits checkpoints only."
                .to_string(),
        );
        return (Vec::new(), false, notes);
    }

    let Ok(distro) = validate_wsl_distro_name(if settings.engine.wsl_distro.trim().is_empty() {
        "Ubuntu"
    } else {
        settings.engine.wsl_distro.trim()
    }) else {
        return (Vec::new(), false, notes);
    };

    let (engine_path, autopilot_root) = match cached_health {
        Some(h) if h.resolved_engine_path.is_some() && h.resolved_autopilot_root.is_some() => (
            h.resolved_engine_path.clone(),
            h.resolved_autopilot_root.clone(),
        ),
        _ => {
            let (_, ep, root, _) = resolve_engine_paths(settings, None, &distro, 8_000, cancel);
            (ep, root)
        }
    };

    let (Some(ep), Some(root)) = (engine_path, autopilot_root) else {
        notes.push(
            "REA Autopilot workspace root not resolved yet; run Check Engine Health.".to_string(),
        );
        return (Vec::new(), false, notes);
    };

    if validate_wsl_posix_path(&ep, "REA Engine Path").is_err()
        || validate_wsl_posix_path(&root, "REA Autopilot Root").is_err()
    {
        return (Vec::new(), false, notes);
    }

    // Discover job workspaces containing job_state.json and invoke real `rea_autopilot.py status --workspace`
    let py_probe = r#"
import json, pathlib, subprocess, sys
engine_py = sys.argv[1]
jobs_dir = pathlib.Path(sys.argv[2]) / "jobs"
out = []
if jobs_dir.is_dir():
    for state_file in sorted(jobs_dir.glob("*/job_state.json"))[:20]:
        ws = state_file.parent
        p = subprocess.run(["python3", engine_py, "status", "--workspace", str(ws)], capture_output=True, text=True, timeout=8)
        if p.returncode == 0:
            try:
                data = json.loads(p.stdout)
                out.append({"workspace": str(ws), "verified": True, "state": data})
            except Exception:
                pass
print(json.dumps(out))
"#;

    let Ok(res) = run_fixed_argv_cancellable(
        "wsl.exe",
        &["-d", &distro, "--exec", "python3", "-", &ep, &root],
        Some(py_probe.as_bytes()),
        12_000,
        cancel,
    ) else {
        notes.push("WSL2 unreachable while checking REA workspace checkpoints.".to_string());
        return (Vec::new(), false, notes);
    };

    if !res.success {
        notes.push(
            "WSL2 REA workspace probe unavailable; local SQLite checkpoints remain active."
                .to_string(),
        );
        return (Vec::new(), false, notes);
    }

    #[derive(serde::Deserialize)]
    struct Item {
        workspace: String,
        verified: bool,
        state: RawReaJobState,
    }

    let Ok(items) = serde_json::from_str::<Vec<Item>>(res.stdout.trim()) else {
        return (Vec::new(), true, notes);
    };

    let workspaces = items
        .into_iter()
        .map(|it| parse_rea_workspace_checkpoint(it.workspace, it.verified, it.state))
        .collect();
    (workspaces, true, notes)
}

pub fn parse_rea_workspace_checkpoint(
    workspace_path: String,
    verified_via_cli: bool,
    raw: RawReaJobState,
) -> ReaWorkspaceCheckpoint {
    let stages = raw
        .stages
        .into_iter()
        .map(|(k, v)| ReaWorkspaceStageInfo {
            stage_key: k,
            status: v.status,
            updated_utc: v.updated_utc,
            detail: v.detail,
        })
        .collect();
    ReaWorkspaceCheckpoint {
        job_id: raw.job_id,
        workspace_path,
        created_utc: raw.created_utc,
        updated_utc: raw.updated_utc,
        stages,
        verified_via_cli,
    }
}

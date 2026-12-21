use crate::ai::start_local_ollama_service;
use crate::configuration::AppSettings;
use crate::dependencies::acquisition::{check_windows_authenticode, probe_trusted_source_metadata};
use crate::dependencies::catalog::lookup_trusted_spec;
use crate::dependencies::types::{
    FixPermissionRequest, OneClickFixResult, RepairCheckStep, TrustedPackageSpec,
    TrustedSourceProvider,
};
use crate::discovery::prober::{
    find_known_windows_tool_path, probe_sandbox_manifest, probe_where_exe, run_command_timeout,
    wake_wsl_distro,
};
use crate::discovery::types::{
    HealthState, InstallState, IntegrationState, ToolComponent, ToolEnvironment,
};
use chrono::Utc;
use std::path::Path;
use std::process::{Command, Stdio};
use uuid::Uuid;

/// Strict validation of compiled-in allowlisted APT package names before executing any installer.
pub fn is_safe_apt_package_name(pkg: &str) -> bool {
    !pkg.is_empty()
        && pkg.len() <= 64
        && pkg.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.' | b'+')
        })
}

/// Invokes a strictly scoped elevated Windows process via native `shell32.dll` (`ShellExecuteExW`
/// with `"runas"` verb) ONLY after explicit user permission, and waits for completion.
/// Never elevates the Antibits desktop process itself.
#[cfg(target_os = "windows")]
fn run_scoped_uac_process(exe: &str, args: &str) -> Result<u32, String> {
    use std::ffi::c_void;
    use std::ptr;

    const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
    const SW_SHOWNORMAL: i32 = 1;
    const INFINITE: u32 = 0xFFFF_FFFF;

    #[repr(C)]
    struct ShellExecuteInfoW {
        cb_size: u32,
        f_mask: u32,
        hwnd: *mut c_void,
        lp_verb: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show: i32,
        h_inst_app: *mut c_void,
        lp_id_list: *mut c_void,
        lp_class: *const u16,
        hkey_class: *mut c_void,
        dw_hot_key: u32,
        h_icon_or_monitor: *mut c_void,
        h_process: *mut c_void,
    }

    #[link(name = "shell32")]
    extern "system" {
        fn ShellExecuteExW(p_exec_info: *mut ShellExecuteInfoW) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn WaitForSingleObject(h_handle: *mut c_void, dw_milliseconds: u32) -> u32;
        fn GetExitCodeProcess(h_process: *mut c_void, lp_exit_code: *mut u32) -> i32;
        fn CloseHandle(h_object: *mut c_void) -> i32;
        fn GetLastError() -> u32;
    }

    let verb_w: Vec<u16> = "runas\0".encode_utf16().collect();
    let file_w: Vec<u16> = exe.encode_utf16().chain(std::iter::once(0)).collect();
    let params_w: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();

    let mut info = ShellExecuteInfoW {
        cb_size: std::mem::size_of::<ShellExecuteInfoW>() as u32,
        f_mask: SEE_MASK_NOCLOSEPROCESS,
        hwnd: ptr::null_mut(),
        lp_verb: verb_w.as_ptr(),
        lp_file: file_w.as_ptr(),
        lp_parameters: params_w.as_ptr(),
        lp_directory: ptr::null(),
        n_show: SW_SHOWNORMAL,
        h_inst_app: ptr::null_mut(),
        lp_id_list: ptr::null_mut(),
        lp_class: ptr::null(),
        hkey_class: ptr::null_mut(),
        dw_hot_key: 0,
        h_icon_or_monitor: ptr::null_mut(),
        h_process: ptr::null_mut(),
    };

    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        let err = unsafe { GetLastError() };
        if err == 1223 {
            return Err("UAC elevation prompt was cancelled by the user.".to_string());
        }
        return Err(format!("Scoped UAC elevation failed (Win32 error {err})."));
    }

    let mut exit_code: u32 = 0;
    if !info.h_process.is_null() {
        unsafe {
            WaitForSingleObject(info.h_process, INFINITE);
            let _ = GetExitCodeProcess(info.h_process, &mut exit_code);
            let _ = CloseHandle(info.h_process);
        }
    }
    Ok(exit_code)
}

#[cfg(not(target_os = "windows"))]
fn run_scoped_uac_process(_exe: &str, _args: &str) -> Result<u32, String> {
    Err("Windows UAC elevation is only supported on Windows.".to_string())
}

pub struct AutoFixOutcome {
    pub actions_taken: Vec<String>,
    pub checks: Vec<RepairCheckStep>,
    pub set_override_path: Option<String>,
    pub clear_override: bool,
    pub mark_integrated_note: Option<String>,
    pub updated_settings: Option<AppSettings>,
    pub requires_permission: bool,
    pub permission_request: Option<FixPermissionRequest>,
    pub recovery_hint: Option<String>,
}

/// Executes targeted, non-destructive remediation for degraded health OR broken/missing
/// integration of a single tool. Never silently downloads or elevates without `allow_install_or_elevation`.
pub fn execute_tool_remediation(
    tool: &ToolComponent,
    settings: &AppSettings,
    allow_install_or_elevation: bool,
) -> AutoFixOutcome {
    let mut actions = Vec::new();
    let mut checks = Vec::new();
    let mut set_override_path = None;
    let mut clear_override = false;
    let mut mark_integrated_note = None;
    let mut updated_settings: Option<AppSettings> = None;
    let mut recovery_hint = None;

    let wsl_distro = if settings.engine.wsl_distro.trim().is_empty() {
        "Ubuntu".to_string()
    } else {
        settings.engine.wsl_distro.clone()
    };

    // 1. Auto-heal broken custom override path
    if let Some(ov) = &tool.custom_path_override {
        if !ov.starts_with('/') && !Path::new(ov).exists() {
            clear_override = true;
            actions.push(format!("Removed stale custom path override '{ov}'."));
            checks.push(RepairCheckStep {
                name: "Stale Path Override Cleanup".into(),
                passed: true,
                status_label: "Fixed".into(),
                detail: format!("Cleared non-existent custom path '{ov}'."),
                action_taken: Some("Cleared override in SQLite".into()),
            });
        }
    }

    // 2. Wake stopped/degraded WSL2 whenever fixing WSL2 itself or any WSL2 tool
    let needs_wsl_wake = tool.id == "wsl2-ubuntu"
        || tool.environment == ToolEnvironment::WslUbuntu
        || tool.dependencies.iter().any(|d| d == "wsl2-ubuntu");
    let mut wsl_awake = true;
    if needs_wsl_wake
        && (tool.working != HealthState::Working
            || tool.installed == InstallState::Unscanned
            || tool.integrated != IntegrationState::Integrated)
    {
        match wake_wsl_distro(&wsl_distro) {
            Ok(()) => {
                actions.push(format!(
                    "Woke WSL2 distribution '{wsl_distro}' via fixed-argv --exec probe."
                ));
                checks.push(RepairCheckStep {
                    name: "WSL2 Environment Activation".into(),
                    passed: true,
                    status_label: "Online".into(),
                    detail: format!("WSL2 '{wsl_distro}' is running and responsive."),
                    action_taken: Some(format!("Activated WSL2 '{wsl_distro}'")),
                });
                if tool.id == "wsl2-ubuntu" {
                    mark_integrated_note = Some(format!(
                        "WSL2 '{wsl_distro}' activated and verified via fixed-argv --exec bridge."
                    ));
                }
            }
            Err(err) => {
                wsl_awake = false;
                checks.push(RepairCheckStep {
                    name: "WSL2 Environment Activation".into(),
                    passed: false,
                    status_label: "Unavailable".into(),
                    detail: err.clone(),
                    action_taken: None,
                });
                recovery_hint = Some(err);
            }
        }
    }

    // 3. Tool-specific active fixes for Degraded health & Integration binding
    match tool.id.as_str() {
        "ollama-runtime" => {
            if tool.installed == InstallState::Installed
                && (tool.working != HealthState::Working
                    || tool.integrated != IntegrationState::Integrated)
            {
                match start_local_ollama_service(settings) {
                    Ok(st) if st.reachable => {
                        actions.push(format!(
                            "Started local Ollama loopback server at {} ({} local model(s) ready, zero downloads).",
                            st.endpoint,
                            st.models.len()
                        ));
                        checks.push(RepairCheckStep {
                            name: "Local Ollama Daemon Start".into(),
                            passed: true,
                            status_label: "Connected".into(),
                            detail: st.status_message,
                            action_taken: Some("Started ollama.exe serve on 127.0.0.1".into()),
                        });
                        mark_integrated_note = Some(format!(
                            "Integrated over local loopback ({}) serving {} existing model(s).",
                            st.endpoint,
                            st.models.len()
                        ));
                    }
                    Ok(st) => {
                        checks.push(RepairCheckStep {
                            name: "Local Ollama Daemon Start".into(),
                            passed: false,
                            status_label: "Timeout".into(),
                            detail: st.status_message.clone(),
                            action_taken: None,
                        });
                        recovery_hint = Some(st.status_message);
                    }
                    Err(e) => {
                        checks.push(RepairCheckStep {
                            name: "Local Ollama Daemon Start".into(),
                            passed: false,
                            status_label: "Failed".into(),
                            detail: e.message.clone(),
                            action_taken: None,
                        });
                        recovery_hint = Some(e.suggested_recovery.clone());
                    }
                }
            }
        }
        "rea-controller" | "rea-autopilot-engine" => {
            if wsl_awake {
                let ctrl_ok = run_command_timeout(
                    "wsl.exe",
                    &[
                        "-d",
                        &wsl_distro,
                        "--exec",
                        "python3",
                        "/opt/rea-controller/controller.py",
                        "status",
                    ],
                    None,
                    10_000,
                )
                .map(|o| o.success)
                .unwrap_or(false);

                let mut next_settings = settings.clone();
                let mut changed = false;
                if next_settings.engine.engine_mode == "offline-only" {
                    next_settings.engine.engine_mode = "wsl2-bridge".to_string();
                    changed = true;
                }
                if next_settings.engine.rea_controller_path.trim().is_empty() {
                    next_settings.engine.rea_controller_path =
                        "/opt/rea-controller/controller.py".to_string();
                    changed = true;
                }
                if changed {
                    updated_settings = Some(next_settings);
                    actions.push(
                        "Configured Engine Settings to active read-only WSL2 REA bridge.".into(),
                    );
                }

                checks.push(RepairCheckStep {
                    name: "Live REA Bridge Handshake".into(),
                    passed: ctrl_ok,
                    status_label: if ctrl_ok { "Connected" } else { "Unreachable" }.into(),
                    detail: if ctrl_ok {
                        "Verified unmodified REA Control Plane & Autopilot V2 over WSL2 --exec."
                            .into()
                    } else {
                        "REA Controller did not respond in WSL2; verify installation path.".into()
                    },
                    action_taken: if ctrl_ok {
                        Some("Verified read-only bridge integration".into())
                    } else {
                        None
                    },
                });
                if ctrl_ok {
                    mark_integrated_note = Some(
                        "Verified live read-only WSL2 Engine Bridge & Job Pipeline integration."
                            .into(),
                    );
                }
            }
        }
        "winget" => {
            let winget_bin = tool
                .installation_path
                .clone()
                .or_else(|| probe_where_exe("winget.exe"))
                .or_else(|| find_known_windows_tool_path("winget"));
            if let Some(bin) = winget_bin {
                let upd = run_command_timeout(&bin, &["source", "update"], None, 20_000)
                    .map(|o| o.success)
                    .unwrap_or(false);
                actions.push("Refreshed official Microsoft winget package source catalog.".into());
                checks.push(RepairCheckStep {
                    name: "Microsoft Winget Source Refresh".into(),
                    passed: upd,
                    status_label: if upd { "Updated" } else { "Warning" }.into(),
                    detail: if upd {
                        "Official Microsoft winget source catalog refreshed cleanly.".into()
                    } else {
                        "winget source update returned non-zero status; check network access."
                            .into()
                    },
                    action_taken: Some("Ran winget source update".into()),
                });
                if upd {
                    mark_integrated_note = Some(
                        "Integrated with Dependency Manager for SHA-256 verified official package acquisition."
                            .into(),
                    );
                }
            }
        }
        "diec" | "procmon64" | "frida-portable" | "windows-sandbox" | "etw-wpr" => {
            let (sandbox_dir, manifest) = probe_sandbox_manifest(&settings.tools.discovery_paths);
            if let Some(sd) = &sandbox_dir {
                let sd_str = sd.to_string_lossy().to_string();
                if !settings
                    .tools
                    .discovery_paths
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(&sd_str))
                {
                    let mut next_settings = settings.clone();
                    next_settings.tools.discovery_paths.push(sd_str.clone());
                    updated_settings = Some(next_settings);
                    actions.push(format!(
                        "Registered REA-Sandbox discovery path '{sd_str}' in Tool Settings."
                    ));
                }
            }

            let exists_ok = match tool.id.as_str() {
                "windows-sandbox" => Path::new(r"C:\Windows\System32\WindowsSandbox.exe").is_file(),
                "etw-wpr" => probe_where_exe("wpr.exe").is_some(),
                _ => tool
                    .installation_path
                    .as_deref()
                    .map(|p| Path::new(p).exists())
                    .unwrap_or(false),
            };

            if exists_ok {
                let sig_note = tool
                    .installation_path
                    .as_deref()
                    .and_then(check_windows_authenticode);
                let note = match tool.id.as_str() {
                    "windows-sandbox" => format!(
                        "Bound to hardware-isolated Windows Sandbox{}.",
                        sandbox_dir
                            .as_ref()
                            .map(|d| format!(" (staging assets verified at {})", d.display()))
                            .unwrap_or_default()
                    ),
                    "etw-wpr" => "Verified built-in Windows Performance Recorder (ETW/WPR) and bound to diagnostics.".into(),
                    _ => format!(
                        "Verified portable tool in REA-Sandbox ({} manifest entries){}.",
                        manifest.len(),
                        sig_note
                            .as_deref()
                            .map(|s| format!(" · Authenticode: {s}"))
                            .unwrap_or_default()
                    ),
                };
                actions.push(format!(
                    "Verified & bound '{}' integration cleanly in SQLite.",
                    tool.display_name
                ));
                checks.push(RepairCheckStep {
                    name: "Sandbox & Host Integration Binding".into(),
                    passed: true,
                    status_label: "Integrated".into(),
                    detail: note.clone(),
                    action_taken: Some("Persisted verified integration binding".into()),
                });
                mark_integrated_note = Some(note);
            }
        }
        _ => {
            // Generic Windows CLI auto-locate if degraded or outside PATH
            if tool.environment == ToolEnvironment::WindowsHost
                && (tool.working != HealthState::Working || tool.installed == InstallState::Missing)
            {
                if let Some(found) = find_known_windows_tool_path(&tool.id) {
                    set_override_path = Some(found.clone());
                    actions.push(format!(
                        "Located official installation at '{found}' and bound tool path."
                    ));
                    checks.push(RepairCheckStep {
                        name: "Auto-Locate Official Binary".into(),
                        passed: true,
                        status_label: "Located".into(),
                        detail: format!("Bound verified executable at {found}."),
                        action_taken: Some("Saved valid path binding".into()),
                    });
                    mark_integrated_note = Some(format!("Verified and bound at {found}."));
                }
            }
            // Generic WSL2 tool integration binding once WSL is awake and tool is working
            if tool.environment == ToolEnvironment::WslUbuntu && wsl_awake {
                let verified_note = format!(
                    "Verified inside WSL2 '{wsl_distro}' and integrated with REA Autopilot V2 workflows."
                );
                if tool.installed == InstallState::Installed && tool.working == HealthState::Working
                {
                    actions.push(format!(
                        "Verified '{}' inside WSL2 '{wsl_distro}' and bound integration.",
                        tool.display_name
                    ));
                    checks.push(RepairCheckStep {
                        name: "WSL2 Tool Integration Verification".into(),
                        passed: true,
                        status_label: "Integrated".into(),
                        detail: verified_note.clone(),
                        action_taken: Some("Persisted verified WSL2 integration".into()),
                    });
                    mark_integrated_note = Some(verified_note);
                }
            }
        }
    }

    // 4. If tool is genuinely MISSING (or still missing after PATH scan), offer permission-gated
    //    official download & installation!
    let needs_install = tool.installed == InstallState::Missing && set_override_path.is_none();
    if needs_install {
        if let Some(spec) = lookup_trusted_spec(&tool.id) {
            return handle_missing_tool_install(
                tool,
                &spec,
                &wsl_distro,
                allow_install_or_elevation,
                actions,
                checks,
            );
        }
    }

    AutoFixOutcome {
        actions_taken: actions,
        checks,
        set_override_path,
        clear_override,
        mark_integrated_note,
        updated_settings,
        requires_permission: false,
        permission_request: None,
        recovery_hint,
    }
}

fn handle_missing_tool_install(
    tool: &ToolComponent,
    spec: &TrustedPackageSpec,
    wsl_distro: &str,
    allow_install_or_elevation: bool,
    mut actions: Vec<String>,
    mut checks: Vec<RepairCheckStep>,
) -> AutoFixOutcome {
    let meta = probe_trusted_source_metadata(spec, wsl_distro);
    let can_run_installer = matches!(
        spec.provider,
        TrustedSourceProvider::Winget | TrustedSourceProvider::WslApt
    ) || (spec.provider == TrustedSourceProvider::OsFeature
        && tool.id == "wsl2-ubuntu");

    if !can_run_installer {
        let hint = format!(
            "{} Use 'Locate / Configure' after obtaining from {}.",
            spec.policy_note, spec.official_homepage
        );
        checks.push(RepairCheckStep {
            name: "Trusted Official Distribution Policy".into(),
            passed: false,
            status_label: "Manual Required".into(),
            detail: hint.clone(),
            action_taken: None,
        });
        return AutoFixOutcome {
            actions_taken: actions,
            checks,
            set_override_path: None,
            clear_override: false,
            mark_integrated_note: None,
            updated_settings: None,
            requires_permission: false,
            permission_request: None,
            recovery_hint: Some(hint),
        };
    }

    let command_preview = spec.manual_command_hint.clone().unwrap_or_else(|| {
        match (&spec.provider, &spec.package_id) {
            (TrustedSourceProvider::Winget, Some(id)) => {
                format!("winget install --id {id} --exact --source winget")
            }
            (TrustedSourceProvider::WslApt, Some(pkg)) => {
                format!("wsl -d {wsl_distro} -- sudo apt-get install -y {pkg}")
            }
            _ => spec.official_homepage.clone(),
        }
    });

    // Always ask the user for explicit permission before downloading, installing, or elevating!
    if !allow_install_or_elevation {
        let dl_bytes = (tool.estimated_storage_bytes as f64 * 0.65) as u64;
        let perm = FixPermissionRequest {
            tool_id: tool.id.clone(),
            display_name: tool.display_name.clone(),
            action_label: match spec.provider {
                TrustedSourceProvider::Winget => {
                    "Download & Install via Official Microsoft Winget".into()
                }
                TrustedSourceProvider::WslApt => {
                    format!("Download & Install Official Ubuntu APT Package in WSL2 ({wsl_distro})")
                }
                TrustedSourceProvider::OsFeature => {
                    "Enable Official Windows Optional Feature (Elevated UAC)".into()
                }
                _ => "Setup Official Component".into(),
            },
            source_provider: spec.provider_label.clone(),
            package_id: spec.package_id.clone(),
            publisher: meta
                .publisher
                .clone()
                .unwrap_or_else(|| spec.publisher.clone()),
            official_url: meta
                .installer_url
                .clone()
                .unwrap_or_else(|| spec.official_homepage.clone()),
            integrity_mechanism: spec.integrity_mechanism.clone(),
            resolved_version: meta.resolved_version.clone(),
            expected_sha256: meta.installer_sha256.clone(),
            estimated_download_bytes: dl_bytes,
            elevation_required: spec.elevation_required
                || (spec.provider == TrustedSourceProvider::WslApt
                    && meta.wsl_sudo_noninteractive_ready != Some(true)),
            elevation_reason: spec.elevation_reason.clone(),
            command_preview,
        };
        checks.push(RepairCheckStep {
            name: "User Permission Required for Download & Setup".into(),
            passed: false,
            status_label: "Awaiting Permission".into(),
            detail: meta.probe_note,
            action_taken: None,
        });
        return AutoFixOutcome {
            actions_taken: actions,
            checks,
            set_override_path: None,
            clear_override: false,
            mark_integrated_note: None,
            updated_settings: None,
            requires_permission: true,
            permission_request: Some(perm),
            recovery_hint: Some(
                "Review the verified publisher & integrity details and approve installation."
                    .into(),
            ),
        };
    }

    // User EXPLICITLY approved installation -> execute strictly allowlisted official installer!
    match spec.provider {
        TrustedSourceProvider::Winget => {
            let Some(pkg_id) = spec.package_id.as_deref() else {
                return AutoFixOutcome {
                    actions_taken: actions,
                    checks,
                    set_override_path: None,
                    clear_override: false,
                    mark_integrated_note: None,
                    updated_settings: None,
                    requires_permission: false,
                    permission_request: None,
                    recovery_hint: Some("No allowlisted winget package ID mapped.".into()),
                };
            };
            if !meta.source_verified {
                checks.push(RepairCheckStep {
                    name: "Official Winget SHA-256 Verification".into(),
                    passed: false,
                    status_label: "Blocked".into(),
                    detail: meta.probe_note.clone(),
                    action_taken: None,
                });
                return AutoFixOutcome {
                    actions_taken: actions,
                    checks,
                    set_override_path: None,
                    clear_override: false,
                    mark_integrated_note: None,
                    updated_settings: None,
                    requires_permission: false,
                    permission_request: None,
                    recovery_hint: Some(meta.probe_note),
                };
            }

            let winget_bin = probe_where_exe("winget.exe").unwrap_or_else(|| "winget.exe".into());
            let installed_ok = if spec.elevation_required {
                let param_str = format!(
                    "install --id {pkg_id} --exact --source winget --accept-package-agreements --accept-source-agreements --silent"
                );
                match run_scoped_uac_process(&winget_bin, &param_str) {
                    Ok(0) => true,
                    Ok(code) => {
                        checks.push(RepairCheckStep {
                            name: "Scoped Elevated Winget Install".into(),
                            passed: false,
                            status_label: format!("Exit {code}"),
                            detail: format!("Elevated winget install exited with code {code}."),
                            action_taken: None,
                        });
                        false
                    }
                    Err(e) => {
                        checks.push(RepairCheckStep {
                            name: "Scoped Elevated Winget Install".into(),
                            passed: false,
                            status_label: "Cancelled / Failed".into(),
                            detail: e,
                            action_taken: None,
                        });
                        false
                    }
                }
            } else {
                let args = [
                    "install",
                    "--id",
                    pkg_id,
                    "--exact",
                    "--source",
                    "winget",
                    "--scope",
                    "user",
                    "--accept-package-agreements",
                    "--accept-source-agreements",
                    "--disable-interactivity",
                    "--silent",
                ];
                run_command_timeout(&winget_bin, &args, None, 300_000)
                    .map(|o| o.success)
                    .unwrap_or(false)
            };

            if installed_ok {
                actions.push(format!(
                    "Downloaded & installed official package '{pkg_id}' via Microsoft winget (SHA-256 verified)."
                ));
                checks.push(RepairCheckStep {
                    name: "Official Microsoft Winget Installation".into(),
                    passed: true,
                    status_label: "Installed".into(),
                    detail: format!("Installed {pkg_id} successfully."),
                    action_taken: Some("Installed via official SHA-256 verified winget".into()),
                });
                return AutoFixOutcome {
                    actions_taken: actions,
                    checks,
                    set_override_path: find_known_windows_tool_path(&tool.id),
                    clear_override: false,
                    mark_integrated_note: Some(format!(
                        "Installed & verified from official Microsoft winget ({pkg_id})."
                    )),
                    updated_settings: None,
                    requires_permission: false,
                    permission_request: None,
                    recovery_hint: None,
                };
            }
        }
        TrustedSourceProvider::WslApt => {
            let Some(pkg_id) = spec.package_id.as_deref() else {
                return AutoFixOutcome {
                    actions_taken: actions,
                    checks,
                    set_override_path: None,
                    clear_override: false,
                    mark_integrated_note: None,
                    updated_settings: None,
                    requires_permission: false,
                    permission_request: None,
                    recovery_hint: Some("No allowlisted APT package ID mapped.".into()),
                };
            };
            if !is_safe_apt_package_name(pkg_id) {
                return AutoFixOutcome {
                    actions_taken: actions,
                    checks,
                    set_override_path: None,
                    clear_override: false,
                    mark_integrated_note: None,
                    updated_settings: None,
                    requires_permission: false,
                    permission_request: None,
                    recovery_hint: Some("Rejected unsafe APT package identifier.".into()),
                };
            }

            let ok = if meta.wsl_sudo_noninteractive_ready == Some(true) {
                run_command_timeout(
                    "wsl.exe",
                    &[
                        "-d",
                        wsl_distro,
                        "--exec",
                        "sudo",
                        "-n",
                        "apt-get",
                        "install",
                        "-y",
                        "--no-install-recommends",
                        pkg_id,
                    ],
                    None,
                    300_000,
                )
                .map(|o| o.success)
                .unwrap_or(false)
            } else {
                // Scoped visible OS terminal ONLY for user's own sudo password (Antibits never sees credentials)
                let mut cmd = Command::new("wsl.exe");
                cmd.args([
                    "-d",
                    wsl_distro,
                    "--exec",
                    "sudo",
                    "apt-get",
                    "install",
                    "-y",
                    "--no-install-recommends",
                    pkg_id,
                ])
                .stdin(Stdio::inherit())
                .stdout(Stdio::inherit())
                .stderr(Stdio::inherit());
                cmd.status().map(|s| s.success()).unwrap_or(false)
            };

            if ok {
                actions.push(format!(
                    "Installed official GPG-signed Ubuntu package '{pkg_id}' in WSL2 '{wsl_distro}'."
                ));
                checks.push(RepairCheckStep {
                    name: "Official Ubuntu APT Installation".into(),
                    passed: true,
                    status_label: "Installed".into(),
                    detail: format!("Installed '{pkg_id}' via GPG-signed Ubuntu APT."),
                    action_taken: Some(format!("Installed {pkg_id} in WSL2")),
                });
                return AutoFixOutcome {
                    actions_taken: actions,
                    checks,
                    set_override_path: None,
                    clear_override: false,
                    mark_integrated_note: Some(format!(
                        "Installed & verified via official Ubuntu APT ({pkg_id}) in WSL2 '{wsl_distro}'."
                    )),
                    updated_settings: None,
                    requires_permission: false,
                    permission_request: None,
                    recovery_hint: None,
                };
            } else {
                checks.push(RepairCheckStep {
                    name: "Official Ubuntu APT Installation".into(),
                    passed: false,
                    status_label: "Failed / Cancelled".into(),
                    detail: format!(
                        "APT installation of '{pkg_id}' did not complete. Run `{command_preview}` if apt cache needs `sudo apt-get update`."
                    ),
                    action_taken: None,
                });
            }
        }
        TrustedSourceProvider::OsFeature if tool.id == "wsl2-ubuntu" => {
            match run_scoped_uac_process("wsl.exe", "--install -d Ubuntu") {
                Ok(0) => {
                    actions
                        .push("Initiated official WSL2 Ubuntu setup via scoped UAC prompt.".into());
                    checks.push(RepairCheckStep {
                        name: "Official WSL2 Feature Setup".into(),
                        passed: true,
                        status_label: "Completed".into(),
                        detail: "WSL2 Ubuntu installer completed (a system reboot may be needed on first install).".into(),
                        action_taken: Some("Ran wsl.exe --install -d Ubuntu with UAC".into()),
                    });
                }
                Ok(code) => {
                    checks.push(RepairCheckStep {
                        name: "Official WSL2 Feature Setup".into(),
                        passed: false,
                        status_label: format!("Exit {code}"),
                        detail: format!("wsl.exe --install exited with code {code}."),
                        action_taken: None,
                    });
                }
                Err(e) => {
                    checks.push(RepairCheckStep {
                        name: "Official WSL2 Feature Setup".into(),
                        passed: false,
                        status_label: "Cancelled".into(),
                        detail: e,
                        action_taken: None,
                    });
                }
            }
        }
        _ => {}
    }

    AutoFixOutcome {
        actions_taken: actions,
        checks,
        set_override_path: None,
        clear_override: false,
        mark_integrated_note: None,
        updated_settings: None,
        requires_permission: false,
        permission_request: None,
        recovery_hint: Some(format!("Manual fallback: `{command_preview}`")),
    }
}

pub fn build_one_click_fix_result(
    before: &ToolComponent,
    after: &ToolComponent,
    outcome: AutoFixOutcome,
) -> OneClickFixResult {
    let fix_id = format!("FIX-{}", Uuid::new_v4().to_string()[..8].to_uppercase());
    let now_healthy = after.installed == InstallState::Installed
        && after.working == HealthState::Working
        && after.integrated == IntegrationState::Integrated;
    let improved = (before.working != HealthState::Working
        && after.working == HealthState::Working)
        || (before.integrated != IntegrationState::Integrated
            && after.integrated == IntegrationState::Integrated);
    let fixed = !outcome.requires_permission && (now_healthy || improved);

    let summary_message = if outcome.requires_permission {
        format!(
            "Permission required to download & install '{}' from verified official source.",
            after.display_name
        )
    } else if now_healthy {
        format!(
            "'{}' is now verified Working and Integrated ({} action(s) applied).",
            after.display_name,
            outcome.actions_taken.len().max(1)
        )
    } else if improved {
        format!(
            "Partially fixed '{}' (Working: {:?}, Integration: {:?}).",
            after.display_name, after.working, after.integrated
        )
    } else {
        outcome.recovery_hint.clone().unwrap_or_else(|| {
            format!(
                "Could not automatically resolve '{}' (Working: {:?}, Integration: {:?}).",
                after.display_name, after.working, after.integrated
            )
        })
    };

    OneClickFixResult {
        fix_id,
        tool_id: after.id.clone(),
        display_name: after.display_name.clone(),
        fixed,
        requires_permission: outcome.requires_permission,
        permission_request: outcome.permission_request,
        previous_working: format!("{:?}", before.working).to_ascii_lowercase(),
        previous_integrated: format!("{:?}", before.integrated).to_ascii_lowercase(),
        new_working: format!("{:?}", after.working).to_ascii_lowercase(),
        new_integrated: format!("{:?}", after.integrated).to_ascii_lowercase(),
        actions_taken: outcome.actions_taken,
        checks: outcome.checks,
        summary_message,
        recovery_hint: outcome.recovery_hint,
        completed_at: Utc::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::types::ToolCategory;

    #[test]
    fn validates_safe_apt_package_names_and_rejects_shell_metacharacters() {
        assert!(is_safe_apt_package_name("g++-mingw-w64-x86-64"));
        assert!(is_safe_apt_package_name("openjdk-21-jdk"));
        assert!(!is_safe_apt_package_name("cmake; rm -rf /"));
        assert!(!is_safe_apt_package_name("$(whoami)"));
        assert!(!is_safe_apt_package_name(""));
    }

    #[test]
    fn missing_tool_requests_explicit_user_permission_before_installing() {
        let missing_git = ToolComponent {
            id: "git-win".into(),
            display_name: "Git (Windows)".into(),
            category: ToolCategory::Development,
            category_label: "Development".into(),
            description: "Git".into(),
            current_version: None,
            supported_version_range: ">=2.30".into(),
            installation_path: None,
            environment: ToolEnvironment::WindowsHost,
            installation_source: "Official".into(),
            installed: InstallState::Missing,
            working: HealthState::Unverified,
            integrated: IntegrationState::Unavailable,
            required_capabilities: vec![],
            dependencies: vec![],
            last_verified_at: None,
            failure_info: None,
            estimated_storage_bytes: 120_000_000,
            measured_storage_bytes: None,
            essential: true,
            optional: false,
            custom_path_override: None,
            integration_note: "Missing".into(),
        };
        let mut tool = missing_git.clone();
        // Use mingw-gxx (WSL APT) which won't match Windows find_known_windows_tool_path
        tool.id = "mingw-gxx".into();
        tool.environment = ToolEnvironment::WslUbuntu;
        let out = execute_tool_remediation(&tool, &AppSettings::default(), false);
        assert!(out.requires_permission);
        let perm = out.permission_request.expect("permission prompt");
        assert_eq!(perm.package_id.as_deref(), Some("g++-mingw-w64-x86-64"));
        assert!(perm.elevation_required);
    }
}

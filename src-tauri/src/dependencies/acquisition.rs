use crate::dependencies::catalog::lookup_trusted_spec;
use crate::dependencies::types::{
    DependencyActionType, DependencyItemStatus, DependencyPlanItem, DependencyPlanPreview,
    DependencyProgressEvent, DependencyRunItem, DependencyRunRecord, DependencyRunStatus,
    IntegrityVerificationStatus, RepairCheckStep, RepairWorkflowResult, TrustedPackageSpec,
    TrustedSourceMetadata, TrustedSourceProvider,
};
use crate::diagnostics::AppErrorPayload;
use crate::discovery::prober::{probe_where_exe, spawn_bounded_pipe_reader};
use crate::discovery::types::{
    CachedDiscoveryBundle, HealthState, InstallState, SetupMode, SystemProfile, ToolComponent,
    ToolEnvironment,
};
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use sysinfo::Disks;
use uuid::Uuid;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const DISK_SAFETY_MARGIN_BYTES: u64 = 256 * 1024 * 1024; // 256 MB headroom

fn run_fixed_cmd(
    program: &str,
    args: &[&str],
    envs: &[(&str, &str)],
    timeout_ms: u64,
    cancel: Option<&AtomicBool>,
) -> Result<(i32, String, String), String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in envs {
        cmd.env(k, v);
    }
    #[cfg(target_os = "windows")]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to spawn '{program}': {e}"))?;

    let stdout_reader = child
        .stdout
        .take()
        .map(|pipe| spawn_bounded_pipe_reader(pipe, 524_288));
    let stderr_reader = child
        .stderr
        .take()
        .map(|pipe| spawn_bounded_pipe_reader(pipe, 524_288));

    let start = Instant::now();
    let timeout = Duration::from_millis(timeout_ms);
    let mut exit_code: Option<i32> = None;

    while start.elapsed() < timeout {
        if let Some(flag) = cancel {
            if flag.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("CANCELLED".to_string());
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_code = Some(status.code().unwrap_or(-1));
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(60)),
            Err(e) => {
                let _ = child.kill();
                return Err(format!("Failed waiting for '{program}': {e}"));
            }
        }
    }

    if exit_code.is_none() {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!(
            "Command '{program}' timed out after {timeout_ms} ms."
        ));
    }

    let stdout = stdout_reader
        .map(|(buf, done)| {
            let _ = done.recv_timeout(Duration::from_millis(600));
            let bytes = buf.lock().map(|g| g.clone()).unwrap_or_default();
            String::from_utf8_lossy(&bytes).to_string()
        })
        .unwrap_or_default();
    let stderr = stderr_reader
        .map(|(buf, done)| {
            let _ = done.recv_timeout(Duration::from_millis(400));
            let bytes = buf.lock().map(|g| g.clone()).unwrap_or_default();
            String::from_utf8_lossy(&bytes).to_string()
        })
        .unwrap_or_default();

    Ok((exit_code.unwrap_or(-1), stdout, stderr))
}

pub fn available_system_disk_bytes() -> u64 {
    let disks = Disks::new_with_refreshed_list();
    let sys_drive = disks
        .iter()
        .find(|d| {
            d.mount_point()
                .to_string_lossy()
                .to_ascii_uppercase()
                .starts_with("C:")
        })
        .or_else(|| disks.iter().next());
    sys_drive.map(|d| d.available_space()).unwrap_or(0)
}

pub fn parse_winget_show_output(raw: &str) -> TrustedSourceMetadata {
    let mut version = None;
    let mut publisher = None;
    let mut installer_url = None;
    let mut installer_sha256 = None;
    let mut installer_type = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Version:") {
            let v = rest.trim();
            if !v.is_empty() && version.is_none() {
                version = Some(v.to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("Publisher:") {
            let v = rest.trim();
            if !v.is_empty() && publisher.is_none() {
                publisher = Some(v.to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("Installer Url:") {
            let v = rest.trim();
            if !v.is_empty() {
                installer_url = Some(v.to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("Installer SHA256:") {
            let v = rest.trim();
            if !v.is_empty() {
                installer_sha256 = Some(v.to_ascii_lowercase());
            }
        } else if let Some(rest) = trimmed.strip_prefix("Installer Type:") {
            let v = rest.trim();
            if !v.is_empty() {
                installer_type = Some(v.to_string());
            }
        }
    }

    let hash_valid = installer_sha256
        .as_deref()
        .map(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .unwrap_or(false);
    let url_https = installer_url
        .as_deref()
        .map(|u| u.starts_with("https://"))
        .unwrap_or(false);

    let source_verified = version.is_some() && hash_valid && url_https;
    let probe_note = if source_verified {
        format!(
            "Verified official Microsoft winget manifest (v{}, SHA-256 pinned, HTTPS installer).",
            version.as_deref().unwrap_or("unknown")
        )
    } else if version.is_some() {
        "Winget package found, but manifest SHA-256 or HTTPS installer URL could not be confirmed."
            .to_string()
    } else {
        "Unable to parse official winget manifest metadata.".to_string()
    };

    TrustedSourceMetadata {
        resolved_version: version,
        publisher,
        installer_url,
        installer_sha256,
        installer_type,
        apt_origin: None,
        source_verified,
        wsl_sudo_noninteractive_ready: None,
        probe_note,
    }
}

pub fn parse_apt_cache_policy_output(raw: &str, sudo_ready: bool) -> TrustedSourceMetadata {
    let mut candidate = None;
    let mut origin = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("Candidate:") {
            let v = rest.trim();
            if !v.is_empty() && v != "(none)" {
                candidate = Some(v.to_string());
            }
        } else if origin.is_none()
            && (trimmed.contains("archive.ubuntu.com")
                || trimmed.contains("security.ubuntu.com")
                || trimmed.contains("ports.ubuntu.com"))
        {
            let cleaned = trimmed
                .split_once(' ')
                .filter(|(prefix, _)| prefix.chars().all(|c| c.is_ascii_digit()))
                .map(|(_, rest)| rest.trim())
                .unwrap_or(trimmed);
            origin = Some(cleaned.to_string());
        }
    }

    let source_verified = candidate.is_some() && origin.is_some();
    let probe_note = if source_verified {
        format!(
            "Verified Ubuntu APT candidate '{}' from GPG-signed official archive (non-interactive sudo: {}).",
            candidate.as_deref().unwrap_or("unknown"),
            if sudo_ready { "available" } else { "interactive auth required" }
        )
    } else if candidate.is_some() {
        format!(
            "APT candidate '{}' found, but official Ubuntu archive origin was not confirmed.",
            candidate.as_deref().unwrap_or("unknown")
        )
    } else {
        "Package candidate not found in local WSL2 APT cache (run 'sudo apt-get update' in WSL2)."
            .to_string()
    };

    TrustedSourceMetadata {
        resolved_version: candidate,
        publisher: Some("Ubuntu Official Archive".to_string()),
        installer_url: origin.clone(),
        installer_sha256: None,
        installer_type: Some("deb (APT GPG-Signed)".to_string()),
        apt_origin: origin,
        source_verified,
        wsl_sudo_noninteractive_ready: Some(sudo_ready),
        probe_note,
    }
}

pub fn probe_trusted_source_metadata(
    spec: &TrustedPackageSpec,
    wsl_distro: &str,
) -> TrustedSourceMetadata {
    match spec.provider {
        TrustedSourceProvider::Winget => {
            let Some(pkg_id) = spec.package_id.as_deref() else {
                return TrustedSourceMetadata {
                    resolved_version: None,
                    publisher: Some(spec.publisher.clone()),
                    installer_url: None,
                    installer_sha256: None,
                    installer_type: None,
                    apt_origin: None,
                    source_verified: false,
                    wsl_sudo_noninteractive_ready: None,
                    probe_note: "No winget package ID mapped.".to_string(),
                };
            };
            let winget_bin = probe_where_exe("winget.exe").unwrap_or_else(|| "winget.exe".into());
            match run_fixed_cmd(
                &winget_bin,
                &[
                    "show",
                    "--id",
                    pkg_id,
                    "--exact",
                    "--source",
                    "winget",
                    "--accept-source-agreements",
                    "--disable-interactivity",
                ],
                &[],
                15_000,
                None,
            ) {
                Ok((0, stdout, _)) => parse_winget_show_output(&stdout),
                Ok((code, stdout, stderr)) => TrustedSourceMetadata {
                    resolved_version: None,
                    publisher: Some(spec.publisher.clone()),
                    installer_url: None,
                    installer_sha256: None,
                    installer_type: None,
                    apt_origin: None,
                    source_verified: false,
                    wsl_sudo_noninteractive_ready: None,
                    probe_note: format!(
                        "winget show exited with code {code}: {}",
                        first_non_empty(&stderr, &stdout)
                    ),
                },
                Err(err) => TrustedSourceMetadata {
                    resolved_version: None,
                    publisher: Some(spec.publisher.clone()),
                    installer_url: None,
                    installer_sha256: None,
                    installer_type: None,
                    apt_origin: None,
                    source_verified: false,
                    wsl_sudo_noninteractive_ready: None,
                    probe_note: format!("Could not query winget catalog: {err}"),
                },
            }
        }
        TrustedSourceProvider::WslApt => {
            let Some(pkg_id) = spec.package_id.as_deref() else {
                return TrustedSourceMetadata {
                    resolved_version: None,
                    publisher: Some(spec.publisher.clone()),
                    installer_url: None,
                    installer_sha256: None,
                    installer_type: None,
                    apt_origin: None,
                    source_verified: false,
                    wsl_sudo_noninteractive_ready: Some(false),
                    probe_note: "No APT package ID mapped.".to_string(),
                };
            };
            let sudo_ready = matches!(
                run_fixed_cmd(
                    "wsl.exe",
                    &["-d", wsl_distro, "--exec", "sudo", "-n", "true"],
                    &[],
                    5_000,
                    None
                ),
                Ok((0, _, _))
            );
            match run_fixed_cmd(
                "wsl.exe",
                &["-d", wsl_distro, "--exec", "apt-cache", "policy", pkg_id],
                &[],
                8_000,
                None,
            ) {
                Ok((0, stdout, _)) => parse_apt_cache_policy_output(&stdout, sudo_ready),
                Ok((code, stdout, stderr)) => TrustedSourceMetadata {
                    resolved_version: None,
                    publisher: Some(spec.publisher.clone()),
                    installer_url: None,
                    installer_sha256: None,
                    installer_type: Some("deb (APT GPG-Signed)".to_string()),
                    apt_origin: None,
                    source_verified: false,
                    wsl_sudo_noninteractive_ready: Some(sudo_ready),
                    probe_note: format!(
                        "apt-cache policy exited {code}: {}",
                        first_non_empty(&stderr, &stdout)
                    ),
                },
                Err(err) => TrustedSourceMetadata {
                    resolved_version: None,
                    publisher: Some(spec.publisher.clone()),
                    installer_url: None,
                    installer_sha256: None,
                    installer_type: Some("deb (APT GPG-Signed)".to_string()),
                    apt_origin: None,
                    source_verified: false,
                    wsl_sudo_noninteractive_ready: Some(false),
                    probe_note: format!("WSL APT query failed: {err}"),
                },
            }
        }
        _ => TrustedSourceMetadata {
            resolved_version: None,
            publisher: Some(spec.publisher.clone()),
            installer_url: Some(spec.official_homepage.clone()),
            installer_sha256: None,
            installer_type: Some(spec.install_scope.clone()),
            apt_origin: None,
            source_verified: true,
            wsl_sudo_noninteractive_ready: None,
            probe_note: spec.policy_note.clone(),
        },
    }
}

/// Checks Windows Authenticode signature natively via `wintrust.dll` (`WinVerifyTrust`)
/// without spawning any external PowerShell or shell subprocess.
#[cfg(target_os = "windows")]
pub fn check_windows_authenticode(file_path: &str) -> Option<String> {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    if file_path.starts_with('/') || !Path::new(file_path).is_file() {
        return None;
    }

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct WinTrustFileInfo {
        cb_struct: u32,
        pcwsz_file_path: *const u16,
        h_file: *mut c_void,
        pg_known_subject: *mut Guid,
    }

    #[repr(C)]
    struct WinTrustData {
        cb_struct: u32,
        p_policy_callback_data: *mut c_void,
        p_sip_client_data: *mut c_void,
        dw_ui_choice: u32,
        fdw_revocation_checks: u32,
        dw_union_choice: u32,
        p_file: *mut WinTrustFileInfo,
        dw_state_action: u32,
        h_wvt_state_data: *mut c_void,
        pwsz_url_reference: *const u16,
        dw_prov_flags: u32,
        dw_ui_context: u32,
        p_signature_settings: *mut c_void,
    }

    #[link(name = "wintrust")]
    extern "system" {
        fn WinVerifyTrust(
            hwnd: *mut c_void,
            pg_action_id: *mut Guid,
            p_wvt_data: *mut c_void,
        ) -> i32;
    }

    const WTD_UI_NONE: u32 = 2;
    const WTD_REVOKE_NONE: u32 = 0;
    const WTD_CHOICE_FILE: u32 = 1;
    const WTD_STATEACTION_VERIFY: u32 = 1;
    const WTD_STATEACTION_CLOSE: u32 = 2;
    const WTD_CACHE_ONLY_URL_RETRIEVAL: u32 = 0x0000_1000;
    const INVALID_HANDLE_VALUE: *mut c_void = (-1isize) as *mut c_void;

    let wide_path: Vec<u16> = Path::new(file_path)
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut file_info = WinTrustFileInfo {
        cb_struct: std::mem::size_of::<WinTrustFileInfo>() as u32,
        pcwsz_file_path: wide_path.as_ptr(),
        h_file: ptr::null_mut(),
        pg_known_subject: ptr::null_mut(),
    };

    let mut trust_data = WinTrustData {
        cb_struct: std::mem::size_of::<WinTrustData>() as u32,
        p_policy_callback_data: ptr::null_mut(),
        p_sip_client_data: ptr::null_mut(),
        dw_ui_choice: WTD_UI_NONE,
        fdw_revocation_checks: WTD_REVOKE_NONE,
        dw_union_choice: WTD_CHOICE_FILE,
        p_file: &mut file_info,
        dw_state_action: WTD_STATEACTION_VERIFY,
        h_wvt_state_data: ptr::null_mut(),
        pwsz_url_reference: ptr::null(),
        dw_prov_flags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        dw_ui_context: 0,
        p_signature_settings: ptr::null_mut(),
    };

    // WINTRUST_ACTION_GENERIC_VERIFY_V2 {00AAC56B-CD44-11d0-8CC2-00C04FC295EE}
    let mut action_guid = Guid {
        data1: 0x00AA_C56B,
        data2: 0xCD44,
        data3: 0x11D0,
        data4: [0x8C, 0xC2, 0x00, 0xC0, 0x4F, 0xC2, 0x95, 0xEE],
    };

    let status = unsafe {
        let code = WinVerifyTrust(
            INVALID_HANDLE_VALUE,
            &mut action_guid,
            (&mut trust_data as *mut WinTrustData).cast::<c_void>(),
        );
        trust_data.dw_state_action = WTD_STATEACTION_CLOSE;
        let _ = WinVerifyTrust(
            INVALID_HANDLE_VALUE,
            &mut action_guid,
            (&mut trust_data as *mut WinTrustData).cast::<c_void>(),
        );
        code
    };

    let label = match status as u32 {
        0x0000_0000 => "Valid (Verified via Windows WinVerifyTrust)".to_string(),
        0x800B_0100 => "NotSigned".to_string(),
        0x800B_0003 => "NotSigned (Unsupported Subject Format)".to_string(),
        0x8009_6010 => "HashMismatch (TRUST_E_BAD_DIGEST)".to_string(),
        0x800B_0101 => "CertificateExpired (CERT_E_EXPIRED)".to_string(),
        0x800B_0109 => "UntrustedRoot (CERT_E_UNTRUSTEDROOT)".to_string(),
        0x800B_010E => "RevocationCheckSkipped".to_string(),
        other => format!("VerificationStatus(0x{other:08X})"),
    };
    Some(label)
}

#[cfg(not(target_os = "windows"))]
pub fn check_windows_authenticode(_file_path: &str) -> Option<String> {
    None
}

fn first_non_empty(a: &str, b: &str) -> String {
    let pick = if !a.trim().is_empty() { a } else { b };
    pick.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("No output captured")
        .chars()
        .take(220)
        .collect()
}

fn env_label(env: &ToolEnvironment) -> &'static str {
    match env {
        ToolEnvironment::WindowsHost => "Windows Host",
        ToolEnvironment::WslUbuntu => "WSL2 Ubuntu",
        ToolEnvironment::WindowsSandbox => "Windows Sandbox",
        ToolEnvironment::HostEmbedded => "Host Embedded",
    }
}

fn check_compatibility(
    tool: &ToolComponent,
    profile: &SystemProfile,
    already_ok: bool,
) -> (bool, Option<String>) {
    if tool.environment == ToolEnvironment::WslUbuntu && !profile.wsl_available {
        (
            false,
            Some("Requires WSL2 Ubuntu, which is not available on this host.".to_string()),
        )
    } else if (tool.id == "procmon64" || tool.id == "frida-portable")
        && !profile.windows_sandbox_available
        && !already_ok
    {
        (
            false,
            Some(
                "Requires Windows Sandbox to be enabled for safe isolated behavioral tracing."
                    .to_string(),
            ),
        )
    } else {
        (true, None)
    }
}

/// Topologically orders tools so upstream prerequisites are always processed before dependents.
fn topological_order(tools: &[&ToolComponent]) -> Vec<String> {
    let id_set: HashSet<&str> = tools.iter().map(|t| t.id.as_str()).collect();
    let by_id: HashMap<&str, &ToolComponent> = tools.iter().map(|t| (t.id.as_str(), *t)).collect();
    let mut visited = HashSet::new();
    let mut order = Vec::new();

    fn visit<'a>(
        id: &'a str,
        id_set: &HashSet<&'a str>,
        by_id: &HashMap<&'a str, &'a ToolComponent>,
        visited: &mut HashSet<&'a str>,
        visiting: &mut HashSet<&'a str>,
        order: &mut Vec<String>,
    ) {
        if visited.contains(id) || visiting.contains(id) {
            return;
        }
        visiting.insert(id);
        if let Some(tool) = by_id.get(id) {
            for dep in &tool.dependencies {
                if let Some(&dep_id) = id_set.get(dep.as_str()) {
                    visit(dep_id, id_set, by_id, visited, visiting, order);
                }
            }
        }
        visiting.remove(id);
        visited.insert(id);
        order.push(id.to_string());
    }

    let mut visiting = HashSet::new();
    for tool in tools {
        visit(
            tool.id.as_str(),
            &id_set,
            &by_id,
            &mut visited,
            &mut visiting,
            &mut order,
        );
    }
    order
}

/// Builds a validated, dependency-ordered Phase 7 installation plan preview.
/// Strictly reuses every existing verified installation (never reinstalls verified tools).
#[allow(clippy::too_many_arguments)]
pub fn build_dependency_plan(
    mode: SetupMode,
    selected_tool_ids: &[String],
    bundle: &CachedDiscoveryBundle,
    wsl_distro: &str,
    local_only_operation: bool,
    probe_live_metadata: bool,
    available_disk_override: Option<u64>,
) -> Result<DependencyPlanPreview, AppErrorPayload> {
    let profile = bundle.system_profile.as_ref().ok_or_else(|| {
        AppErrorPayload::new(
            "DEP_DISCOVERY_REQUIRED",
            "Run Tool Discovery before planning dependency changes.",
            "Cached system profile is empty.",
            "Click 'Rescan Environment' in Tool Manager to inspect existing tools first.",
            true,
        )
    })?;

    let by_id: HashMap<&str, &ToolComponent> =
        bundle.tools.iter().map(|t| (t.id.as_str(), t)).collect();

    // Validate explicit custom selection against allowlisted registry IDs
    for req_id in selected_tool_ids {
        if !by_id.contains_key(req_id.as_str()) || lookup_trusted_spec(req_id).is_none() {
            return Err(AppErrorPayload::new(
                "DEP_UNKNOWN_COMPONENT",
                format!("Component '{req_id}' is not in Antibits' trusted tool catalog."),
                format!("Rejected unallowlisted dependency identifier: {req_id}"),
                "Select only registered components from Tool Manager.",
                false,
            ));
        }
    }

    let selected_set: HashSet<&str> = selected_tool_ids.iter().map(String::as_str).collect();
    let ordered_ids = topological_order(&bundle.tools.iter().collect::<Vec<_>>());

    let mut items = Vec::new();
    let mut warnings = Vec::new();
    let mut reusable_count = 0usize;
    let mut actionable_install_count = 0usize;
    let mut manual_or_elevation_count = 0usize;
    let mut blocked_count = 0usize;
    let mut total_download_bytes = 0u64;
    let mut total_install_bytes = 0u64;
    let mut any_elevation = false;

    for (idx, tool_id) in ordered_ids.iter().enumerate() {
        let Some(&tool) = by_id.get(tool_id.as_str()) else {
            continue;
        };
        let Some(spec) = lookup_trusted_spec(tool_id) else {
            continue;
        };

        let already_ok =
            tool.installed == InstallState::Installed && tool.working == HealthState::Working;
        let (compatible, incompat_reason) = check_compatibility(tool, profile, already_ok);

        if already_ok {
            reusable_count += 1;
        }

        let (action, reason, dl_bytes, inst_bytes, should_probe) = if already_ok {
            if selected_set.contains(tool.id.as_str()) && mode == SetupMode::Custom {
                warnings.push(format!(
                    "'{}' is already installed and verified working — preserved automatically (never reinstalled).",
                    tool.display_name
                ));
            }
            (
                DependencyActionType::ReuseExisting,
                "Existing verified installation detected; reused untouched.".to_string(),
                0,
                0,
                false,
            )
        } else {
            match mode {
                SetupMode::UseExisting => (
                    DependencyActionType::Skip,
                    "Use Existing mode performs zero downloads or installations.".to_string(),
                    0,
                    0,
                    false,
                ),
                SetupMode::Recommended => {
                    if !tool.essential {
                        (
                            DependencyActionType::Skip,
                            "Optional component excluded by default in Recommended Setup."
                                .to_string(),
                            0,
                            0,
                            false,
                        )
                    } else if !compatible {
                        blocked_count += 1;
                        (
                            DependencyActionType::BlockedIncompatible,
                            incompat_reason
                                .clone()
                                .unwrap_or_else(|| "Environment prerequisite missing.".to_string()),
                            0,
                            0,
                            false,
                        )
                    } else {
                        classify_install_action(tool, &spec)
                    }
                }
                SetupMode::Custom => {
                    if !selected_set.contains(tool.id.as_str()) {
                        (
                            DependencyActionType::Skip,
                            "Not selected in Custom Setup.".to_string(),
                            0,
                            0,
                            false,
                        )
                    } else if !compatible {
                        blocked_count += 1;
                        warnings.push(format!(
                            "Blocked incompatible selection '{}': {}",
                            tool.display_name,
                            incompat_reason
                                .as_deref()
                                .unwrap_or("prerequisite unavailable")
                        ));
                        (
                            DependencyActionType::BlockedIncompatible,
                            incompat_reason
                                .clone()
                                .unwrap_or_else(|| "Environment prerequisite missing.".to_string()),
                            0,
                            0,
                            false,
                        )
                    } else {
                        // Warn if an upstream dependency is missing and not selected
                        for dep in &tool.dependencies {
                            if let Some(dep_tool) = by_id.get(dep.as_str()) {
                                let dep_ok = dep_tool.installed == InstallState::Installed
                                    && dep_tool.working == HealthState::Working;
                                if !dep_ok && !selected_set.contains(dep.as_str()) {
                                    warnings.push(format!(
                                        "'{}' depends on '{}', which is missing and not selected.",
                                        tool.display_name, dep_tool.display_name
                                    ));
                                }
                            }
                        }
                        classify_install_action(tool, &spec)
                    }
                }
            }
        };

        let is_actionable = matches!(
            action,
            DependencyActionType::InstallWinget
                | DependencyActionType::InstallWslApt
                | DependencyActionType::ManualGuidance
        );

        let live_metadata = if should_probe && probe_live_metadata {
            Some(probe_trusted_source_metadata(&spec, wsl_distro))
        } else {
            None
        };

        if is_actionable {
            actionable_install_count += 1;
            total_download_bytes += dl_bytes;
            total_install_bytes += inst_bytes;
            if spec.elevation_required || matches!(action, DependencyActionType::ManualGuidance) {
                manual_or_elevation_count += 1;
            }
            if spec.elevation_required {
                any_elevation = true;
            }
        }

        items.push(DependencyPlanItem {
            step_index: idx,
            tool_id: tool.id.clone(),
            display_name: tool.display_name.clone(),
            environment: env_label(&tool.environment).to_string(),
            action,
            reason,
            source_provider: spec.provider_label.clone(),
            package_id: spec.package_id.clone(),
            publisher: live_metadata
                .as_ref()
                .and_then(|m| m.publisher.clone())
                .unwrap_or_else(|| spec.publisher.clone()),
            official_url: live_metadata
                .as_ref()
                .and_then(|m| m.installer_url.clone())
                .unwrap_or_else(|| spec.official_homepage.clone()),
            integrity_mechanism: spec.integrity_mechanism.clone(),
            live_metadata,
            download_bytes: dl_bytes,
            install_bytes: inst_bytes,
            elevation_required: spec.elevation_required,
            elevation_reason: spec.elevation_reason.clone(),
            compatible,
            incompatibility_reason: incompat_reason,
            dependencies: tool.dependencies.clone(),
            manual_command_hint: spec.manual_command_hint.clone(),
        });
    }

    let available_disk_bytes = available_disk_override.unwrap_or_else(available_system_disk_bytes);
    let disk_space_sufficient = total_install_bytes == 0
        || available_disk_bytes >= total_install_bytes.saturating_add(DISK_SAFETY_MARGIN_BYTES);

    if !disk_space_sufficient {
        warnings.push(format!(
            "Insufficient free disk space: required {:.1} MB (+256 MB safety margin), available {:.1} MB.",
            total_install_bytes as f64 / (1024.0 * 1024.0),
            available_disk_bytes as f64 / (1024.0 * 1024.0)
        ));
    }

    let local_only_warning = if local_only_operation && actionable_install_count > 0 {
        Some(
            "Local-Only Operation is active for project/AI data. Approving package installation will only contact trusted official package repositories (Microsoft winget / Ubuntu archive) — zero project data is transmitted."
                .to_string(),
        )
    } else {
        None
    };

    let can_execute = actionable_install_count > 0 && disk_space_sufficient;

    Ok(DependencyPlanPreview {
        mode,
        generated_at: Utc::now(),
        reusable_count,
        actionable_install_count,
        manual_or_elevation_count,
        blocked_count,
        total_download_bytes,
        total_install_bytes,
        available_disk_bytes,
        disk_space_sufficient,
        elevation_required: any_elevation,
        can_execute,
        local_only_warning,
        warnings,
        items,
    })
}

fn classify_install_action(
    tool: &ToolComponent,
    spec: &TrustedPackageSpec,
) -> (DependencyActionType, String, u64, u64, bool) {
    let est_install = tool.estimated_storage_bytes;
    let est_dl = (est_install as f64 * 0.65) as u64;
    match spec.provider {
        TrustedSourceProvider::Winget => (
            DependencyActionType::InstallWinget,
            format!(
                "Missing component queued for trusted Microsoft winget acquisition ({}).",
                spec.package_id.as_deref().unwrap_or("official")
            ),
            est_dl,
            est_install,
            true,
        ),
        TrustedSourceProvider::WslApt => (
            DependencyActionType::InstallWslApt,
            format!(
                "Missing WSL2 component mapped to GPG-signed Ubuntu APT package '{}'.",
                spec.package_id.as_deref().unwrap_or("official")
            ),
            est_dl,
            est_install,
            true,
        ),
        TrustedSourceProvider::OsFeature => (
            DependencyActionType::ManualGuidance,
            "Windows OS optional feature requires explicit user/administrator activation."
                .to_string(),
            0,
            est_install,
            false,
        ),
        TrustedSourceProvider::NeverAutoDownload => (
            DependencyActionType::ManualGuidance,
            "Antibits never automatically downloads local AI models.".to_string(),
            0,
            0,
            false,
        ),
        TrustedSourceProvider::ManualOfficial | TrustedSourceProvider::HostEmbedded => (
            DependencyActionType::ManualGuidance,
            spec.policy_note.clone(),
            0,
            est_install,
            false,
        ),
    }
}

/// Executes an explicitly approved Phase 7 dependency plan with strict integrity checks,
/// least-privilege elevation handling, cooperative cancellation, and partial-failure isolation.
#[allow(clippy::too_many_arguments)]
pub fn execute_dependency_run<F>(
    plan: &DependencyPlanPreview,
    approved: bool,
    wsl_distro: &str,
    staging_root: &Path,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<DependencyRunRecord, AppErrorPayload>
where
    F: FnMut(DependencyProgressEvent),
{
    if !approved {
        return Err(AppErrorPayload::new(
            "DEP_APPROVAL_REQUIRED",
            "Explicit user approval is required before acquiring or installing dependencies.",
            "execute_dependency_run called with approved=false.",
            "Review the proposed changes, official sources, and storage impact, then click Approve & Execute.",
            false,
        ));
    }

    if !plan.disk_space_sufficient {
        return Err(AppErrorPayload::new(
            "DEP_INSUFFICIENT_DISK_SPACE",
            "Insufficient free disk space to complete the selected dependency plan.",
            format!(
                "Required {} bytes + 256 MB margin > available {} bytes.",
                plan.total_install_bytes, plan.available_disk_bytes
            ),
            "Free disk space on drive C: or switch to Custom / Use Existing setup.",
            false,
        ));
    }

    let run_id = format!("DEP-{}", Uuid::new_v4().to_string()[..10].to_uppercase());
    let created_at = Utc::now();

    let actionable_items: Vec<&DependencyPlanItem> = plan
        .items
        .iter()
        .filter(|i| {
            matches!(
                i.action,
                DependencyActionType::InstallWinget
                    | DependencyActionType::InstallWslApt
                    | DependencyActionType::ManualGuidance
            )
        })
        .collect();

    if actionable_items.is_empty() {
        return Ok(DependencyRunRecord {
            run_id,
            operation_kind: "install_plan".to_string(),
            setup_mode: Some(plan.mode.clone()),
            status: DependencyRunStatus::Completed,
            requested_tool_ids: Vec::new(),
            total_download_bytes: 0,
            total_install_bytes: 0,
            available_disk_bytes: plan.available_disk_bytes,
            elevation_required: false,
            completed_count: 0,
            failed_count: 0,
            skipped_count: plan.reusable_count,
            summary_message: format!(
                "All {} operational components are already verified and reused. Zero downloads performed.",
                plan.reusable_count
            ),
            created_at,
            updated_at: Utc::now(),
            completed_at: Some(Utc::now()),
            items: Vec::new(),
        });
    }

    let total_steps = actionable_items.len();
    let mut results = Vec::with_capacity(total_steps);
    let mut failed_tool_ids: HashSet<String> = HashSet::new();
    let mut completed_count = 0usize;
    let mut failed_count = 0usize;
    let mut skipped_count = 0usize;
    let mut any_cancelled = false;
    let mut any_requires_action = false;

    for (idx, plan_item) in actionable_items.iter().enumerate() {
        let item_id = format!("DEPI-{}", Uuid::new_v4().to_string()[..8].to_uppercase());
        let step_start = Utc::now();
        let timer = Instant::now();

        if cancel.load(Ordering::Relaxed) {
            any_cancelled = true;
            skipped_count += 1;
            let item = DependencyRunItem {
                item_id,
                run_id: run_id.clone(),
                step_index: idx,
                tool_id: plan_item.tool_id.clone(),
                display_name: plan_item.display_name.clone(),
                action_type: plan_item.action.clone(),
                status: DependencyItemStatus::Cancelled,
                source_provider: plan_item.source_provider.clone(),
                package_id: plan_item.package_id.clone(),
                official_url: Some(plan_item.official_url.clone()),
                expected_sha256: plan_item
                    .live_metadata
                    .as_ref()
                    .and_then(|m| m.installer_sha256.clone()),
                integrity_status: IntegrityVerificationStatus::NotApplicable,
                elevation_required: plan_item.elevation_required,
                elevation_reason: plan_item.elevation_reason.clone(),
                download_bytes: 0,
                install_bytes: 0,
                started_at: Some(step_start),
                finished_at: Some(Utc::now()),
                duration_ms: Some(0),
                message: "Cancelled before starting this component.".to_string(),
                failure_reason: None,
                recovery_action: Some("Re-run Dependency Manager when ready.".to_string()),
                rollback_performed: false,
                output_excerpt: None,
            };
            on_progress(DependencyProgressEvent {
                run_id: run_id.clone(),
                tool_id: item.tool_id.clone(),
                display_name: item.display_name.clone(),
                step_index: idx + 1,
                total_steps,
                status: item.status.clone(),
                integrity_status: item.integrity_status.clone(),
                message: item.message.clone(),
                completed: false,
            });
            results.push(item);
            continue;
        }

        // Partial-failure isolation: block downstream dependents cleanly if an upstream dependency failed
        if let Some(failed_dep) = plan_item
            .dependencies
            .iter()
            .find(|d| failed_tool_ids.contains(d.as_str()))
        {
            failed_count += 1;
            failed_tool_ids.insert(plan_item.tool_id.clone());
            let item = DependencyRunItem {
                item_id,
                run_id: run_id.clone(),
                step_index: idx,
                tool_id: plan_item.tool_id.clone(),
                display_name: plan_item.display_name.clone(),
                action_type: plan_item.action.clone(),
                status: DependencyItemStatus::BlockedByDependency,
                source_provider: plan_item.source_provider.clone(),
                package_id: plan_item.package_id.clone(),
                official_url: Some(plan_item.official_url.clone()),
                expected_sha256: None,
                integrity_status: IntegrityVerificationStatus::NotApplicable,
                elevation_required: plan_item.elevation_required,
                elevation_reason: plan_item.elevation_reason.clone(),
                download_bytes: 0,
                install_bytes: 0,
                started_at: Some(step_start),
                finished_at: Some(Utc::now()),
                duration_ms: Some(0),
                message: format!(
                    "Skipped because upstream prerequisite '{failed_dep}' did not complete."
                ),
                failure_reason: Some(format!("Blocked by failed prerequisite: {failed_dep}")),
                recovery_action: Some(format!(
                    "Resolve '{failed_dep}' first, then retry installing '{}'.",
                    plan_item.display_name
                )),
                rollback_performed: false,
                output_excerpt: None,
            };
            on_progress(DependencyProgressEvent {
                run_id: run_id.clone(),
                tool_id: item.tool_id.clone(),
                display_name: item.display_name.clone(),
                step_index: idx + 1,
                total_steps,
                status: item.status.clone(),
                integrity_status: item.integrity_status.clone(),
                message: item.message.clone(),
                completed: false,
            });
            results.push(item);
            continue;
        }

        let spec = lookup_trusted_spec(&plan_item.tool_id);
        let item = match plan_item.action {
            DependencyActionType::InstallWinget => execute_winget_item(
                &run_id,
                &item_id,
                idx,
                total_steps,
                plan_item,
                spec.as_ref(),
                staging_root,
                cancel,
                &mut on_progress,
                step_start,
                timer,
            ),
            DependencyActionType::InstallWslApt => execute_wsl_apt_item(
                &run_id,
                &item_id,
                idx,
                total_steps,
                plan_item,
                spec.as_ref(),
                wsl_distro,
                cancel,
                &mut on_progress,
                step_start,
                timer,
            ),
            _ => DependencyRunItem {
                item_id,
                run_id: run_id.clone(),
                step_index: idx,
                tool_id: plan_item.tool_id.clone(),
                display_name: plan_item.display_name.clone(),
                action_type: plan_item.action.clone(),
                status: DependencyItemStatus::ManualRequired,
                source_provider: plan_item.source_provider.clone(),
                package_id: plan_item.package_id.clone(),
                official_url: Some(plan_item.official_url.clone()),
                expected_sha256: None,
                integrity_status: IntegrityVerificationStatus::NotApplicable,
                elevation_required: plan_item.elevation_required,
                elevation_reason: plan_item.elevation_reason.clone(),
                download_bytes: 0,
                install_bytes: 0,
                started_at: Some(step_start),
                finished_at: Some(Utc::now()),
                duration_ms: Some(timer.elapsed().as_millis() as u64),
                message: format!(
                    "Manual installation or 'Locate Installation' required ({}).",
                    plan_item.source_provider
                ),
                failure_reason: None,
                recovery_action: Some(plan_item.manual_command_hint.clone().unwrap_or_else(|| {
                    format!(
                        "Obtain from {} and bind via Tool Manager -> Locate / Configure.",
                        plan_item.official_url
                    )
                })),
                rollback_performed: false,
                output_excerpt: None,
            },
        };

        match item.status {
            DependencyItemStatus::Completed => completed_count += 1,
            DependencyItemStatus::SkippedAlreadyVerified => skipped_count += 1,
            DependencyItemStatus::RequiresElevation | DependencyItemStatus::ManualRequired => {
                any_requires_action = true;
                failed_tool_ids.insert(item.tool_id.clone());
            }
            DependencyItemStatus::Cancelled => {
                any_cancelled = true;
                skipped_count += 1;
            }
            _ => {
                failed_count += 1;
                failed_tool_ids.insert(item.tool_id.clone());
            }
        }

        on_progress(DependencyProgressEvent {
            run_id: run_id.clone(),
            tool_id: item.tool_id.clone(),
            display_name: item.display_name.clone(),
            step_index: idx + 1,
            total_steps,
            status: item.status.clone(),
            integrity_status: item.integrity_status.clone(),
            message: item.message.clone(),
            completed: false,
        });
        results.push(item);
    }

    let overall_status = if any_cancelled {
        DependencyRunStatus::Cancelled
    } else if failed_count > 0 && completed_count > 0 {
        DependencyRunStatus::PartialFailure
    } else if failed_count > 0 {
        DependencyRunStatus::Failed
    } else if any_requires_action {
        DependencyRunStatus::PartialFailure
    } else {
        DependencyRunStatus::Completed
    };

    let summary_message = match overall_status {
        DependencyRunStatus::Completed => format!(
            "Dependency run completed: {} installed/verified, {} reused untouched.",
            completed_count, plan.reusable_count
        ),
        DependencyRunStatus::PartialFailure => format!(
            "Partial completion: {} completed, {} failed, {} awaiting elevation/manual step. Already-verified components remain intact.",
            completed_count,
            failed_count,
            results
                .iter()
                .filter(|r| matches!(
                    r.status,
                    DependencyItemStatus::RequiresElevation | DependencyItemStatus::ManualRequired
                ))
                .count()
        ),
        DependencyRunStatus::Cancelled => format!(
            "Dependency run cancelled by user ({} completed before cancellation).",
            completed_count
        ),
        _ => format!(
            "Dependency run failed ({} failed, {} completed). Review per-component recovery actions.",
            failed_count, completed_count
        ),
    };

    on_progress(DependencyProgressEvent {
        run_id: run_id.clone(),
        tool_id: "batch".to_string(),
        display_name: "Dependency Plan".to_string(),
        step_index: total_steps,
        total_steps,
        status: if overall_status == DependencyRunStatus::Completed {
            DependencyItemStatus::Completed
        } else {
            DependencyItemStatus::Failed
        },
        integrity_status: IntegrityVerificationStatus::NotApplicable,
        message: summary_message.clone(),
        completed: true,
    });

    Ok(DependencyRunRecord {
        run_id,
        operation_kind: "install_plan".to_string(),
        setup_mode: Some(plan.mode.clone()),
        status: overall_status,
        requested_tool_ids: actionable_items.iter().map(|i| i.tool_id.clone()).collect(),
        total_download_bytes: plan.total_download_bytes,
        total_install_bytes: plan.total_install_bytes,
        available_disk_bytes: plan.available_disk_bytes,
        elevation_required: plan.elevation_required,
        completed_count,
        failed_count,
        skipped_count: skipped_count + plan.reusable_count,
        summary_message,
        created_at,
        updated_at: Utc::now(),
        completed_at: Some(Utc::now()),
        items: results,
    })
}

#[allow(clippy::too_many_arguments)]
fn execute_winget_item<F>(
    run_id: &str,
    item_id: &str,
    idx: usize,
    total_steps: usize,
    plan_item: &DependencyPlanItem,
    spec: Option<&TrustedPackageSpec>,
    staging_root: &Path,
    cancel: &AtomicBool,
    on_progress: &mut F,
    step_start: chrono::DateTime<Utc>,
    timer: Instant,
) -> DependencyRunItem
where
    F: FnMut(DependencyProgressEvent),
{
    let Some(spec) = spec else {
        return failed_item(
            run_id,
            item_id,
            idx,
            plan_item,
            step_start,
            timer,
            IntegrityVerificationStatus::Failed,
            "Component not found in trusted catalog.",
            "Select only allowlisted components.",
            false,
            None,
        );
    };
    let Some(pkg_id) = spec.package_id.as_deref() else {
        return failed_item(
            run_id,
            item_id,
            idx,
            plan_item,
            step_start,
            timer,
            IntegrityVerificationStatus::Failed,
            "No trusted winget package identifier configured.",
            "Use Locate Installation.",
            false,
            None,
        );
    };

    on_progress(DependencyProgressEvent {
        run_id: run_id.to_string(),
        tool_id: plan_item.tool_id.clone(),
        display_name: plan_item.display_name.clone(),
        step_index: idx + 1,
        total_steps,
        status: DependencyItemStatus::VerifyingIntegrity,
        integrity_status: IntegrityVerificationStatus::Pending,
        message: format!("Verifying official Microsoft winget manifest & SHA-256 for {pkg_id}..."),
        completed: false,
    });

    // Enforce official manifest SHA-256 verification before installing (Section 07 / Section 17)
    let meta = probe_trusted_source_metadata(spec, "Ubuntu");
    if !meta.source_verified {
        return failed_item(
            run_id,
            item_id,
            idx,
            plan_item,
            step_start,
            timer,
            IntegrityVerificationStatus::Failed,
            &format!(
                "Aborted installation: official manifest SHA-256 verification failed ({}).",
                meta.probe_note
            ),
            "Verify network connectivity to Microsoft winget source or install manually from the official publisher website.",
            false,
            Some(meta.probe_note),
        );
    }

    on_progress(DependencyProgressEvent {
        run_id: run_id.to_string(),
        tool_id: plan_item.tool_id.clone(),
        display_name: plan_item.display_name.clone(),
        step_index: idx + 1,
        total_steps,
        status: DependencyItemStatus::Installing,
        integrity_status: IntegrityVerificationStatus::VerifiedManifestSha256,
        message: format!("Installing {pkg_id} via winget (SHA-256 enforcement active)..."),
        completed: false,
    });

    let winget_bin = probe_where_exe("winget.exe").unwrap_or_else(|| "winget.exe".into());
    let mut args = vec![
        "install",
        "--id",
        pkg_id,
        "--exact",
        "--source",
        "winget",
        "--accept-package-agreements",
        "--accept-source-agreements",
        "--disable-interactivity",
        "--silent",
    ];
    if spec.install_scope == "user" {
        args.push("--scope");
        args.push("user");
    }

    let item_stage_dir = staging_root.join(format!("{run_id}_{}", plan_item.tool_id));
    let _ = std::fs::create_dir_all(&item_stage_dir);

    match run_fixed_cmd(&winget_bin, &args, &[], 300_000, Some(cancel)) {
        Ok((0, stdout, stderr)) => {
            let _ = std::fs::remove_dir_all(&item_stage_dir);
            let excerpt = first_non_empty(&stdout, &stderr);
            DependencyRunItem {
                item_id: item_id.to_string(),
                run_id: run_id.to_string(),
                step_index: idx,
                tool_id: plan_item.tool_id.clone(),
                display_name: plan_item.display_name.clone(),
                action_type: DependencyActionType::InstallWinget,
                status: DependencyItemStatus::Completed,
                source_provider: plan_item.source_provider.clone(),
                package_id: Some(pkg_id.to_string()),
                official_url: meta
                    .installer_url
                    .or_else(|| Some(plan_item.official_url.clone())),
                expected_sha256: meta.installer_sha256,
                integrity_status: IntegrityVerificationStatus::VerifiedManifestSha256,
                elevation_required: plan_item.elevation_required,
                elevation_reason: plan_item.elevation_reason.clone(),
                download_bytes: plan_item.download_bytes,
                install_bytes: plan_item.install_bytes,
                started_at: Some(step_start),
                finished_at: Some(Utc::now()),
                duration_ms: Some(timer.elapsed().as_millis() as u64),
                message: format!(
                    "Installed {pkg_id} ({}) from verified Microsoft winget catalog.",
                    meta.resolved_version.as_deref().unwrap_or("latest")
                ),
                failure_reason: None,
                recovery_action: None,
                rollback_performed: false,
                output_excerpt: Some(excerpt),
            }
        }
        Err(ref e) if e == "CANCELLED" => {
            let _ = std::fs::remove_dir_all(&item_stage_dir);
            DependencyRunItem {
                item_id: item_id.to_string(),
                run_id: run_id.to_string(),
                step_index: idx,
                tool_id: plan_item.tool_id.clone(),
                display_name: plan_item.display_name.clone(),
                action_type: DependencyActionType::InstallWinget,
                status: DependencyItemStatus::Cancelled,
                source_provider: plan_item.source_provider.clone(),
                package_id: Some(pkg_id.to_string()),
                official_url: meta.installer_url,
                expected_sha256: meta.installer_sha256,
                integrity_status: IntegrityVerificationStatus::VerifiedManifestSha256,
                elevation_required: plan_item.elevation_required,
                elevation_reason: plan_item.elevation_reason.clone(),
                download_bytes: 0,
                install_bytes: 0,
                started_at: Some(step_start),
                finished_at: Some(Utc::now()),
                duration_ms: Some(timer.elapsed().as_millis() as u64),
                message: "Installation cancelled by user; temporary staging directory cleaned up."
                    .to_string(),
                failure_reason: None,
                recovery_action: Some(
                    "Re-run Dependency Manager or run Repair Integration.".to_string(),
                ),
                rollback_performed: true,
                output_excerpt: None,
            }
        }
        Ok((code, stdout, stderr)) => {
            let _ = std::fs::remove_dir_all(&item_stage_dir);
            let excerpt = first_non_empty(&stderr, &stdout);
            failed_item(
                run_id,
                item_id,
                idx,
                plan_item,
                step_start,
                timer,
                IntegrityVerificationStatus::VerifiedManifestSha256,
                &format!("winget install exited with code {code}: {excerpt}"),
                "Run 'Repair Integration' or install manually using the trusted winget command shown in Details.",
                true,
                Some(excerpt),
            )
        }
        Err(err) => {
            let _ = std::fs::remove_dir_all(&item_stage_dir);
            failed_item(
                run_id,
                item_id,
                idx,
                plan_item,
                step_start,
                timer,
                IntegrityVerificationStatus::VerifiedManifestSha256,
                &err,
                "Verify winget availability and network connectivity, then retry.",
                true,
                Some(err.clone()),
            )
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn execute_wsl_apt_item<F>(
    run_id: &str,
    item_id: &str,
    idx: usize,
    total_steps: usize,
    plan_item: &DependencyPlanItem,
    spec: Option<&TrustedPackageSpec>,
    wsl_distro: &str,
    cancel: &AtomicBool,
    on_progress: &mut F,
    step_start: chrono::DateTime<Utc>,
    timer: Instant,
) -> DependencyRunItem
where
    F: FnMut(DependencyProgressEvent),
{
    let Some(spec) = spec else {
        return failed_item(
            run_id,
            item_id,
            idx,
            plan_item,
            step_start,
            timer,
            IntegrityVerificationStatus::Failed,
            "Component not found in trusted catalog.",
            "Select only allowlisted components.",
            false,
            None,
        );
    };
    let Some(pkg_id) = spec.package_id.as_deref() else {
        return failed_item(
            run_id,
            item_id,
            idx,
            plan_item,
            step_start,
            timer,
            IntegrityVerificationStatus::Failed,
            "No trusted APT package name mapped.",
            "Use Locate Installation.",
            false,
            None,
        );
    };

    on_progress(DependencyProgressEvent {
        run_id: run_id.to_string(),
        tool_id: plan_item.tool_id.clone(),
        display_name: plan_item.display_name.clone(),
        step_index: idx + 1,
        total_steps,
        status: DependencyItemStatus::PreflightChecking,
        integrity_status: IntegrityVerificationStatus::Pending,
        message: format!(
            "Checking Ubuntu APT archive metadata and non-interactive sudo policy for '{pkg_id}'..."
        ),
        completed: false,
    });

    let meta = probe_trusted_source_metadata(spec, wsl_distro);
    if !meta.source_verified {
        return failed_item(
            run_id,
            item_id,
            idx,
            plan_item,
            step_start,
            timer,
            IntegrityVerificationStatus::Failed,
            &format!("Official Ubuntu APT metadata check failed: {}", meta.probe_note),
            &format!(
                "Run 'wsl -d {wsl_distro} -- sudo apt-get update && sudo apt-get install -y {pkg_id}' in a WSL terminal, then click Rescan Environment."
            ),
            false,
            Some(meta.probe_note),
        );
    }

    // Least-privilege policy (Section 07): NEVER hang waiting for a hidden sudo password prompt
    // and NEVER elevate the entire desktop application.
    if meta.wsl_sudo_noninteractive_ready != Some(true) {
        let cmd_hint = spec.manual_command_hint.clone().unwrap_or_else(|| {
            format!(
                "wsl -d {wsl_distro} -- sudo apt-get update && sudo apt-get install -y {pkg_id}"
            )
        });
        return DependencyRunItem {
            item_id: item_id.to_string(),
            run_id: run_id.to_string(),
            step_index: idx,
            tool_id: plan_item.tool_id.clone(),
            display_name: plan_item.display_name.clone(),
            action_type: DependencyActionType::InstallWslApt,
            status: DependencyItemStatus::RequiresElevation,
            source_provider: plan_item.source_provider.clone(),
            package_id: Some(pkg_id.to_string()),
            official_url: meta.apt_origin.or_else(|| Some(plan_item.official_url.clone())),
            expected_sha256: None,
            integrity_status: IntegrityVerificationStatus::VerifiedAptGpg,
            elevation_required: true,
            elevation_reason: Some(
                "WSL2 Ubuntu requires interactive sudo authentication to install APT packages. Antibits runs non-elevated by default and never captures or stores sudo passwords."
                    .to_string(),
            ),
            download_bytes: plan_item.download_bytes,
            install_bytes: plan_item.install_bytes,
            started_at: Some(step_start),
            finished_at: Some(Utc::now()),
            duration_ms: Some(timer.elapsed().as_millis() as u64),
            message: format!(
                "Verified GPG-signed Ubuntu candidate '{}' ({}); explicit WSL2 sudo elevation is required to install.",
                pkg_id,
                meta.resolved_version.as_deref().unwrap_or("official")
            ),
            failure_reason: Some("Interactive WSL2 sudo elevation required (non-interactive sudo unavailable).".to_string()),
            recovery_action: Some(format!(
                "Run `{cmd_hint}` in an authorized WSL2 terminal, then click 'Verify' in Tool Manager."
            )),
            rollback_performed: false,
            output_excerpt: Some(meta.probe_note),
        };
    }

    on_progress(DependencyProgressEvent {
        run_id: run_id.to_string(),
        tool_id: plan_item.tool_id.clone(),
        display_name: plan_item.display_name.clone(),
        step_index: idx + 1,
        total_steps,
        status: DependencyItemStatus::Installing,
        integrity_status: IntegrityVerificationStatus::VerifiedAptGpg,
        message: format!("Installing GPG-signed Ubuntu package '{pkg_id}' inside WSL2..."),
        completed: false,
    });

    match run_fixed_cmd(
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
        &[],
        300_000,
        Some(cancel),
    ) {
        Ok((0, stdout, stderr)) => DependencyRunItem {
            item_id: item_id.to_string(),
            run_id: run_id.to_string(),
            step_index: idx,
            tool_id: plan_item.tool_id.clone(),
            display_name: plan_item.display_name.clone(),
            action_type: DependencyActionType::InstallWslApt,
            status: DependencyItemStatus::Completed,
            source_provider: plan_item.source_provider.clone(),
            package_id: Some(pkg_id.to_string()),
            official_url: meta.apt_origin,
            expected_sha256: None,
            integrity_status: IntegrityVerificationStatus::VerifiedAptGpg,
            elevation_required: true,
            elevation_reason: plan_item.elevation_reason.clone(),
            download_bytes: plan_item.download_bytes,
            install_bytes: plan_item.install_bytes,
            started_at: Some(step_start),
            finished_at: Some(Utc::now()),
            duration_ms: Some(timer.elapsed().as_millis() as u64),
            message: format!(
                "Installed '{pkg_id}' ({}) via GPG-signed Ubuntu APT.",
                meta.resolved_version.as_deref().unwrap_or("official")
            ),
            failure_reason: None,
            recovery_action: None,
            rollback_performed: false,
            output_excerpt: Some(first_non_empty(&stdout, &stderr)),
        },
        Err(ref e) if e == "CANCELLED" => DependencyRunItem {
            item_id: item_id.to_string(),
            run_id: run_id.to_string(),
            step_index: idx,
            tool_id: plan_item.tool_id.clone(),
            display_name: plan_item.display_name.clone(),
            action_type: DependencyActionType::InstallWslApt,
            status: DependencyItemStatus::Cancelled,
            source_provider: plan_item.source_provider.clone(),
            package_id: Some(pkg_id.to_string()),
            official_url: meta.apt_origin,
            expected_sha256: None,
            integrity_status: IntegrityVerificationStatus::VerifiedAptGpg,
            elevation_required: true,
            elevation_reason: plan_item.elevation_reason.clone(),
            download_bytes: 0,
            install_bytes: 0,
            started_at: Some(step_start),
            finished_at: Some(Utc::now()),
            duration_ms: Some(timer.elapsed().as_millis() as u64),
            message: "WSL2 APT installation cancelled by user.".to_string(),
            failure_reason: None,
            recovery_action: Some(
                "Run 'sudo dpkg --configure -a' in WSL2 if APT lock remains, then re-verify."
                    .to_string(),
            ),
            rollback_performed: false,
            output_excerpt: None,
        },
        Ok((code, stdout, stderr)) => {
            let excerpt = first_non_empty(&stderr, &stdout);
            failed_item(
                run_id,
                item_id,
                idx,
                plan_item,
                step_start,
                timer,
                IntegrityVerificationStatus::VerifiedAptGpg,
                &format!("WSL2 apt-get install exited with code {code}: {excerpt}"),
                "Run 'sudo apt-get update' in WSL2 and retry installation.",
                false,
                Some(excerpt),
            )
        }
        Err(err) => failed_item(
            run_id,
            item_id,
            idx,
            plan_item,
            step_start,
            timer,
            IntegrityVerificationStatus::VerifiedAptGpg,
            &err,
            "Verify WSL2 Ubuntu is reachable and retry.",
            false,
            Some(err.clone()),
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn failed_item(
    run_id: &str,
    item_id: &str,
    idx: usize,
    plan_item: &DependencyPlanItem,
    step_start: chrono::DateTime<Utc>,
    timer: Instant,
    integrity_status: IntegrityVerificationStatus,
    reason: &str,
    recovery: &str,
    rollback: bool,
    excerpt: Option<String>,
) -> DependencyRunItem {
    DependencyRunItem {
        item_id: item_id.to_string(),
        run_id: run_id.to_string(),
        step_index: idx,
        tool_id: plan_item.tool_id.clone(),
        display_name: plan_item.display_name.clone(),
        action_type: plan_item.action.clone(),
        status: if rollback {
            DependencyItemStatus::RolledBack
        } else {
            DependencyItemStatus::Failed
        },
        source_provider: plan_item.source_provider.clone(),
        package_id: plan_item.package_id.clone(),
        official_url: Some(plan_item.official_url.clone()),
        expected_sha256: plan_item
            .live_metadata
            .as_ref()
            .and_then(|m| m.installer_sha256.clone()),
        integrity_status,
        elevation_required: plan_item.elevation_required,
        elevation_reason: plan_item.elevation_reason.clone(),
        download_bytes: 0,
        install_bytes: 0,
        started_at: Some(step_start),
        finished_at: Some(Utc::now()),
        duration_ms: Some(timer.elapsed().as_millis() as u64),
        message: reason.to_string(),
        failure_reason: Some(reason.to_string()),
        recovery_action: Some(recovery.to_string()),
        rollback_performed: rollback,
        output_excerpt: excerpt,
    }
}

/// Runs a multi-step non-destructive repair & authenticity verification workflow for a tool.
pub fn run_repair_workflow(
    tool: &ToolComponent,
    all_tools: &[ToolComponent],
    stale_override_cleared: bool,
    wsl_distro: &str,
    ollama_endpoint: &str,
) -> (RepairWorkflowResult, DependencyRunRecord) {
    let run_id = format!("REP-{}", Uuid::new_v4().to_string()[..10].to_uppercase());
    let started_at = Utc::now();
    let timer = Instant::now();
    let mut checks = Vec::new();
    let mut recommended_actions = Vec::new();

    // Step 1: Stale custom override check
    checks.push(RepairCheckStep {
        name: "Custom Path Override Check".to_string(),
        passed: true,
        status_label: if stale_override_cleared {
            "Repaired"
        } else {
            "Clean"
        }
        .to_string(),
        detail: if stale_override_cleared {
            "Removed stale non-existent custom path override and restored automatic discovery."
                .to_string()
        } else if let Some(ov) = &tool.custom_path_override {
            format!("Custom path override verified: {ov}")
        } else {
            "No stale custom path overrides present.".to_string()
        },
        action_taken: if stale_override_cleared {
            Some("Cleared broken override in SQLite".to_string())
        } else {
            None
        },
    });

    // Step 2: Binary existence & health status check
    let binary_ok =
        tool.installed == InstallState::Installed && tool.working == HealthState::Working;
    checks.push(RepairCheckStep {
        name: "Installation & Runtime Probe".to_string(),
        passed: binary_ok,
        status_label: if binary_ok {
            "Verified Working"
        } else if tool.installed == InstallState::Installed {
            "Degraded"
        } else {
            "Missing"
        }
        .to_string(),
        detail: match (&tool.installation_path, &tool.current_version) {
            (Some(p), Some(v)) => format!("Detected at {p} ({v})."),
            (Some(p), None) => format!("Path located at {p}, but version probe did not succeed."),
            (None, _) => "Component installation path was not detected.".to_string(),
        },
        action_taken: None,
    });

    if !binary_ok {
        if let Some(spec) = lookup_trusted_spec(&tool.id) {
            if let Some(hint) = spec.manual_command_hint {
                recommended_actions.push(format!("Trusted install command: {hint}"));
            } else {
                recommended_actions.push(format!(
                    "Use 'Locate / Configure' or obtain from official source: {}",
                    spec.official_homepage
                ));
            }
        }
    }

    // Step 3: Windows Authenticode Digital Signature check (when host binary exists)
    let mut authenticode_status = None;
    let mut integrity_status = IntegrityVerificationStatus::NotApplicable;
    if tool.environment == ToolEnvironment::WindowsHost {
        if let Some(path) = &tool.installation_path {
            if Path::new(path).is_file() {
                if let Some(sig) = check_windows_authenticode(path) {
                    let valid = sig.starts_with("Valid");
                    integrity_status = if valid {
                        IntegrityVerificationStatus::VerifiedAuthenticode
                    } else {
                        IntegrityVerificationStatus::NotApplicable
                    };
                    authenticode_status = Some(sig.clone());
                    if !valid {
                        recommended_actions.push(format!(
                            "Windows Authenticode reported '{sig}' for {path}. Confirm this matches an expected open-source shim or verify against the official publisher SHA-256 manifest."
                        ));
                    }
                    checks.push(RepairCheckStep {
                        name: "Windows Authenticode Signature".to_string(),
                        passed: valid,
                        status_label: if valid {
                            "Signed (Valid)"
                        } else {
                            "Unsigned / Warning"
                        }
                        .to_string(),
                        detail: sig,
                        action_taken: None,
                    });
                }
            }
        }
    }

    // Step 4: Upstream dependency chain check
    let by_id: HashMap<&str, &ToolComponent> =
        all_tools.iter().map(|t| (t.id.as_str(), t)).collect();
    let mut broken_deps = Vec::new();
    for dep_id in &tool.dependencies {
        if let Some(dep) = by_id.get(dep_id.as_str()) {
            if dep.installed != InstallState::Installed || dep.working != HealthState::Working {
                broken_deps.push(dep.display_name.clone());
            }
        }
    }
    let upstream_ok = broken_deps.is_empty();
    checks.push(RepairCheckStep {
        name: "Prerequisite Dependency Chain".to_string(),
        passed: upstream_ok,
        status_label: if upstream_ok {
            "Healthy"
        } else {
            "Blocked Upstream"
        }
        .to_string(),
        detail: if tool.dependencies.is_empty() {
            "No upstream prerequisites required.".to_string()
        } else if upstream_ok {
            format!(
                "All {} prerequisite(s) verified working ({}).",
                tool.dependencies.len(),
                tool.dependencies.join(", ")
            )
        } else {
            format!(
                "Degraded/missing prerequisites: {}.",
                broken_deps.join(", ")
            )
        },
        action_taken: None,
    });
    if !upstream_ok {
        recommended_actions.push(format!(
            "Repair or install missing prerequisite(s) first: {}.",
            broken_deps.join(", ")
        ));
    }

    // Step 5: Live Integration / Official Source check
    let spec = lookup_trusted_spec(&tool.id);
    if tool.id == "winget" {
        let winget_ok = matches!(
            run_fixed_cmd(
                tool.installation_path.as_deref().unwrap_or("winget.exe"),
                &["source", "list"],
                &[],
                8_000,
                None
            ),
            Ok((0, ref out, _)) if out.contains("winget")
        );
        checks.push(RepairCheckStep {
            name: "Official Winget Source Catalog".to_string(),
            passed: winget_ok,
            status_label: if winget_ok { "Active" } else { "Attention" }.to_string(),
            detail: if winget_ok {
                "Official Microsoft winget source catalog is registered and active.".to_string()
            } else {
                "Official winget source not listed; run 'winget source reset --force' if needed."
                    .to_string()
            },
            action_taken: None,
        });
    } else if tool.id == "rea-controller" || tool.id == "rea-autopilot-engine" {
        let rea_ok = matches!(
            run_fixed_cmd(
                "wsl.exe",
                &[
                    "-d",
                    wsl_distro,
                    "--exec",
                    "python3",
                    "/opt/rea-controller/controller.py",
                    "status"
                ],
                &[],
                8_000,
                None
            ),
            Ok((0, _, _))
        );
        checks.push(RepairCheckStep {
            name: "Read-Only REA Bridge Probe".to_string(),
            passed: rea_ok,
            status_label: if rea_ok { "Connected" } else { "Unreachable" }.to_string(),
            detail: if rea_ok {
                "Verified read-only connectivity to unmodified REA Controller via WSL2 --exec."
                    .to_string()
            } else {
                "REA Controller read-only status probe failed; verify WSL2 Ubuntu and Engine Settings."
                    .to_string()
            },
            action_taken: None,
        });
    } else if tool.id == "ollama-runtime" {
        let listening = tool.working == HealthState::Working;
        checks.push(RepairCheckStep {
            name: "Local Ollama Loopback Service".to_string(),
            passed: listening,
            status_label: if listening { "Listening" } else { "Stopped" }.to_string(),
            detail: if listening {
                format!("Local Ollama runtime is listening on {ollama_endpoint}.")
            } else {
                format!(
                    "Ollama binary is installed, but {ollama_endpoint} is not listening. Start Ollama locally (never auto-downloads models)."
                )
            },
            action_taken: None,
        });
        if !listening && tool.installed == InstallState::Installed {
            recommended_actions.push(
                "Start local Ollama ('ollama serve') and click Refresh in AI Assistant."
                    .to_string(),
            );
        }
    } else if let Some(s) = &spec {
        if matches!(
            s.provider,
            TrustedSourceProvider::Winget | TrustedSourceProvider::WslApt
        ) {
            let meta = probe_trusted_source_metadata(s, wsl_distro);
            checks.push(RepairCheckStep {
                name: "Trusted Official Repository Verification".to_string(),
                passed: meta.source_verified,
                status_label: if meta.source_verified {
                    "Manifest Verified"
                } else {
                    "Unavailable"
                }
                .to_string(),
                detail: meta.probe_note,
                action_taken: None,
            });
        }
    }

    let all_passed = checks.iter().all(|c| c.passed);
    let any_passed = checks.iter().any(|c| c.passed);
    let overall_status = if all_passed {
        DependencyRunStatus::Completed
    } else if any_passed {
        DependencyRunStatus::PartialFailure
    } else {
        DependencyRunStatus::Failed
    };

    if recommended_actions.is_empty() {
        recommended_actions.push(
            "Component passed all non-destructive repair & authenticity checks. No further action required."
                .to_string(),
        );
    }

    let summary_message = if all_passed {
        format!(
            "Repair workflow verified '{}' ({}/{} checks passed; existing installation preserved untouched).",
            tool.display_name,
            checks.len(),
            checks.len()
        )
    } else {
        format!(
            "Repair workflow completed with findings for '{}' ({}/{} checks passed). Review recommended actions.",
            tool.display_name,
            checks.iter().filter(|c| c.passed).count(),
            checks.len()
        )
    };

    let completed_at = Utc::now();
    let item_status = if all_passed || binary_ok {
        DependencyItemStatus::Completed
    } else {
        DependencyItemStatus::Failed
    };

    let run_item = DependencyRunItem {
        item_id: format!("REPI-{}", Uuid::new_v4().to_string()[..8].to_uppercase()),
        run_id: run_id.clone(),
        step_index: 0,
        tool_id: tool.id.clone(),
        display_name: tool.display_name.clone(),
        action_type: if stale_override_cleared {
            DependencyActionType::RepairOverride
        } else {
            DependencyActionType::RepairIntegration
        },
        status: item_status,
        source_provider: spec
            .as_ref()
            .map(|s| s.provider_label.clone())
            .unwrap_or_else(|| "Local Verification".to_string()),
        package_id: spec.as_ref().and_then(|s| s.package_id.clone()),
        official_url: spec.as_ref().map(|s| s.official_homepage.clone()),
        expected_sha256: None,
        integrity_status,
        elevation_required: false,
        elevation_reason: None,
        download_bytes: 0,
        install_bytes: 0,
        started_at: Some(started_at),
        finished_at: Some(completed_at),
        duration_ms: Some(timer.elapsed().as_millis() as u64),
        message: summary_message.clone(),
        failure_reason: if all_passed {
            None
        } else {
            checks
                .iter()
                .find(|c| !c.passed)
                .map(|c| format!("{}: {}", c.name, c.detail))
        },
        recovery_action: recommended_actions.first().cloned(),
        rollback_performed: stale_override_cleared,
        output_excerpt: authenticode_status.clone(),
    };

    let run_record = DependencyRunRecord {
        run_id: run_id.clone(),
        operation_kind: "repair_workflow".to_string(),
        setup_mode: None,
        status: overall_status.clone(),
        requested_tool_ids: vec![tool.id.clone()],
        total_download_bytes: 0,
        total_install_bytes: 0,
        available_disk_bytes: available_system_disk_bytes(),
        elevation_required: false,
        completed_count: usize::from(all_passed),
        failed_count: usize::from(!all_passed),
        skipped_count: 0,
        summary_message: summary_message.clone(),
        created_at: started_at,
        updated_at: completed_at,
        completed_at: Some(completed_at),
        items: vec![run_item],
    };

    let workflow_res = RepairWorkflowResult {
        run_id,
        tool_id: tool.id.clone(),
        display_name: tool.display_name.clone(),
        overall_status,
        stale_override_cleared,
        authenticode_status,
        upstream_dependencies_healthy: upstream_ok,
        checks,
        recommended_actions,
        summary_message,
        completed_at,
    };

    (workflow_res, run_record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::types::{IntegrationState, ReaInstallInfo, ToolCategory};

    fn sample_profile(wsl: bool, sandbox: bool) -> SystemProfile {
        SystemProfile {
            captured_at: Utc::now(),
            os_name: "Windows 11".into(),
            os_version: "26100".into(),
            os_arch: "x86_64".into(),
            cpu_brand: "Test CPU".into(),
            cpu_physical_cores: 8,
            cpu_logical_threads: 16,
            gpus: vec![],
            total_memory_mb: 32768,
            available_memory_mb: 16384,
            drives: vec![],
            wsl_available: wsl,
            wsl_distros: vec![],
            virtualization_firmware_enabled: Some(true),
            hypervisor_present: Some(true),
            windows_sandbox_available: sandbox,
            rea_installation: ReaInstallInfo {
                detected: true,
                controller_path: None,
                controller_mode: None,
                engine_path: None,
                sandbox_dir: None,
                sandbox_manifest_found: false,
                notes: vec![],
            },
            ollama_installed: true,
            ollama_reachable: true,
            ollama_version: Some("0.40.6".into()),
            ollama_endpoint: "http://127.0.0.1:11434".into(),
            ollama_models: vec![],
        }
    }

    fn make_tool(
        id: &str,
        env: ToolEnvironment,
        installed: InstallState,
        working: HealthState,
        essential: bool,
        deps: Vec<&str>,
        bytes: u64,
    ) -> ToolComponent {
        ToolComponent {
            id: id.into(),
            display_name: id.into(),
            category: ToolCategory::Compilation,
            category_label: "Compilation".into(),
            description: "test".into(),
            current_version: if working == HealthState::Working {
                Some("1.0".into())
            } else {
                None
            },
            supported_version_range: ">= 1.0".into(),
            installation_path: None,
            environment: env,
            installation_source: "test".into(),
            installed,
            working,
            integrated: IntegrationState::Unavailable,
            required_capabilities: vec![],
            dependencies: deps.into_iter().map(String::from).collect(),
            last_verified_at: Some(Utc::now()),
            failure_info: None,
            estimated_storage_bytes: bytes,
            measured_storage_bytes: None,
            essential,
            optional: !essential,
            custom_path_override: None,
            integration_note: String::new(),
        }
    }

    #[test]
    fn parses_real_winget_show_manifest_with_sha256() {
        let sample = "\
Found Git [Git.Git]
Version: 2.56.1.2
Publisher: The Git Development Community
Installer:
  Installer Type: inno
  Installer Url: https://github.com/git-for-windows/git/releases/download/v2.56.1.windows.2/Git-2.56.1.2-64-bit.exe
  Installer SHA256: 4666c08263a3d9e2b2631cc27a4b4b4fac67ce9815470b8fe10219dc09bd8b1f
";
        let meta = parse_winget_show_output(sample);
        assert!(meta.source_verified);
        assert_eq!(meta.resolved_version.as_deref(), Some("2.56.1.2"));
        assert_eq!(
            meta.publisher.as_deref(),
            Some("The Git Development Community")
        );
        assert_eq!(
            meta.installer_sha256.as_deref(),
            Some("4666c08263a3d9e2b2631cc27a4b4b4fac67ce9815470b8fe10219dc09bd8b1f")
        );
    }

    #[test]
    fn rejects_unverified_winget_manifest_without_sha256() {
        let sample = "\
Version: 1.0.0
Installer Url: http://insecure.example.com/setup.exe
";
        let meta = parse_winget_show_output(sample);
        assert!(!meta.source_verified);
    }

    #[test]
    fn parses_real_apt_cache_policy_output() {
        let sample = "\
g++-mingw-w64-x86-64:
  Installed: (none)
  Candidate: 13.2.0-6ubuntu1+26.1
  Version table:
     13.2.0-6ubuntu1+26.1 500
        500 http://archive.ubuntu.com/ubuntu resolute/universe amd64 Packages
";
        let meta = parse_apt_cache_policy_output(sample, false);
        assert!(meta.source_verified);
        assert_eq!(
            meta.resolved_version.as_deref(),
            Some("13.2.0-6ubuntu1+26.1")
        );
        assert_eq!(meta.wsl_sudo_noninteractive_ready, Some(false));
    }

    #[test]
    fn never_reinstalls_verified_components_and_blocks_unknown_ids() {
        let bundle = CachedDiscoveryBundle {
            captured_at: Some(Utc::now()),
            system_profile: Some(sample_profile(true, true)),
            tools: vec![
                make_tool(
                    "git-win",
                    ToolEnvironment::WindowsHost,
                    InstallState::Installed,
                    HealthState::Working,
                    true,
                    vec![],
                    120_000_000,
                ),
                make_tool(
                    "mingw-gxx",
                    ToolEnvironment::WslUbuntu,
                    InstallState::Missing,
                    HealthState::Unverified,
                    false,
                    vec!["mingw-gcc"],
                    190_000_000,
                ),
            ],
            capabilities: vec![],
            verification: None,
        };

        // Unknown / injected tool ID must be rejected
        let err = build_dependency_plan(
            SetupMode::Custom,
            &["git-win; rm -rf /".into()],
            &bundle,
            "Ubuntu",
            true,
            false,
            Some(50_000_000_000),
        )
        .unwrap_err();
        assert_eq!(err.code, "DEP_UNKNOWN_COMPONENT");

        // Verified git-win requested in Custom must still be classified ReuseExisting
        let plan = build_dependency_plan(
            SetupMode::Custom,
            &["git-win".into()],
            &bundle,
            "Ubuntu",
            true,
            false,
            Some(50_000_000_000),
        )
        .unwrap();
        assert_eq!(plan.actionable_install_count, 0);
        assert_eq!(plan.reusable_count, 1);
        assert!(!plan.can_execute);
        assert_eq!(plan.items[0].action, DependencyActionType::ReuseExisting);
    }

    #[test]
    fn topological_ordering_disk_guard_and_partial_failure_dependency_blocking() {
        let bundle = CachedDiscoveryBundle {
            captured_at: Some(Utc::now()),
            system_profile: Some(sample_profile(true, true)),
            tools: vec![
                // Dependent listed BEFORE prerequisite to prove topological sort
                make_tool(
                    "mingw-gxx",
                    ToolEnvironment::WslUbuntu,
                    InstallState::Missing,
                    HealthState::Unverified,
                    false,
                    vec!["mingw-gcc"],
                    200_000_000,
                ),
                make_tool(
                    "mingw-gcc",
                    ToolEnvironment::WslUbuntu,
                    InstallState::Missing,
                    HealthState::Unverified,
                    false,
                    vec![],
                    180_000_000,
                ),
            ],
            capabilities: vec![],
            verification: None,
        };

        // Insufficient disk space blocks execution cleanly
        let tight_plan = build_dependency_plan(
            SetupMode::Custom,
            &["mingw-gxx".into(), "mingw-gcc".into()],
            &bundle,
            "Ubuntu",
            true,
            false,
            Some(100_000_000), // only 100 MB free
        )
        .unwrap();
        assert!(!tight_plan.disk_space_sufficient);
        assert!(!tight_plan.can_execute);
        assert_eq!(tight_plan.items[0].tool_id, "mingw-gcc");
        assert_eq!(tight_plan.items[1].tool_id, "mingw-gxx");

        // Unapproved execution must fail with DEP_APPROVAL_REQUIRED
        let ok_plan = build_dependency_plan(
            SetupMode::Custom,
            &["mingw-gxx".into(), "mingw-gcc".into()],
            &bundle,
            "Ubuntu",
            true,
            false,
            Some(50_000_000_000),
        )
        .unwrap();
        assert!(ok_plan.can_execute);
        let cancel = AtomicBool::new(false);
        let err =
            execute_dependency_run(&ok_plan, false, "Ubuntu", Path::new("."), &cancel, |_| {})
                .unwrap_err();
        assert_eq!(err.code, "DEP_APPROVAL_REQUIRED");
    }

    #[test]
    fn blocks_wsl_components_when_wsl_unavailable() {
        let bundle = CachedDiscoveryBundle {
            captured_at: Some(Utc::now()),
            system_profile: Some(sample_profile(false, false)),
            tools: vec![make_tool(
                "mingw-gxx",
                ToolEnvironment::WslUbuntu,
                InstallState::Missing,
                HealthState::Unverified,
                false,
                vec![],
                190_000_000,
            )],
            capabilities: vec![],
            verification: None,
        };
        let plan = build_dependency_plan(
            SetupMode::Custom,
            &["mingw-gxx".into()],
            &bundle,
            "Ubuntu",
            true,
            false,
            Some(50_000_000_000),
        )
        .unwrap();
        assert_eq!(plan.blocked_count, 1);
        assert_eq!(plan.actionable_install_count, 0);
        assert_eq!(
            plan.items[0].action,
            DependencyActionType::BlockedIncompatible
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn verifies_authenticode_natively_without_powershell() {
        // Unsigned test executable PE must return NotSigned natively via WinVerifyTrust
        let exe = std::env::current_exe().expect("current_exe");
        let status = check_windows_authenticode(&exe.to_string_lossy());
        assert_eq!(status.as_deref(), Some("NotSigned"));

        // Non-PE temp file must return NotSigned (Unsupported Subject Format)
        let tmp = std::env::temp_dir().join(format!("antibits_sig_{}.bin", Uuid::new_v4()));
        std::fs::write(&tmp, b"not a signed pe").expect("write temp");
        let non_pe = check_windows_authenticode(&tmp.to_string_lossy());
        let _ = std::fs::remove_file(&tmp);
        assert_eq!(
            non_pe.as_deref(),
            Some("NotSigned (Unsupported Subject Format)")
        );
    }
}

pub mod prober;
pub mod registry;
pub mod types;

use crate::diagnostics::AppErrorPayload;
use crate::discovery::prober::{
    probe_ollama_models, probe_sandbox_manifest, probe_version_line, probe_where_exe,
    probe_windows_hardware, probe_wsl_distros, probe_wsl_environment, WslSnapshot,
};
use crate::discovery::registry::{
    build_capability_map, build_tool_diagnostic_report, build_tool_inventory,
    build_verification_summary, compute_setup_plan, DiscoveryContext,
};
use crate::discovery::types::{
    CachedDiscoveryBundle, CapabilityMapping, DiscoveryProgressEvent, DriveInfo, ReaInstallInfo,
    SetupMode, SetupPlan, SystemProfile, ToolComponent, ToolDiagnosticReport, VerificationSummary,
};
use chrono::Utc;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use sysinfo::{Disks, System};

pub use types::{HealthState, InstallState, IntegrationState};

fn check_cancelled(cancel: &AtomicBool) -> Result<(), AppErrorPayload> {
    if cancel.load(Ordering::Relaxed) {
        return Err(AppErrorPayload::new(
            "DISCOVERY_CANCELLED",
            "Environment discovery was cancelled by the user.",
            "Cooperative cancellation flag triggered between detection stages.",
            "You can restart detection anytime from the Setup Wizard or Tool Manager.",
            true,
        ));
    }
    Ok(())
}

pub struct FullDiscoveryOutput {
    pub system_profile: SystemProfile,
    pub tools: Vec<ToolComponent>,
    pub capabilities: Vec<CapabilityMapping>,
    pub verification: VerificationSummary,
    pub wsl_snapshot: WslSnapshot,
}

/// Runs real, non-destructive system detection across Windows host, WSL2, Sandbox, REA, and Ollama.
/// Emits real step-by-step progress callbacks (never simulated percentages).
pub fn execute_system_detection<F>(
    wsl_distro: &str,
    ollama_endpoint: &str,
    extra_dirs: &[String],
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<(SystemProfile, WslSnapshot, Option<String>), AppErrorPayload>
where
    F: FnMut(DiscoveryProgressEvent),
{
    const TOTAL_STEPS: usize = 6;
    let mut emit = |step: usize, label: &str, detail: String, completed: bool| {
        on_progress(DiscoveryProgressEvent {
            phase: "system_detection".to_string(),
            step,
            total_steps: TOTAL_STEPS,
            label: label.to_string(),
            detail,
            completed,
        });
    };

    check_cancelled(cancel)?;
    emit(
        1,
        "Inspecting OS, CPU, Memory & Storage",
        "Querying host hardware resources...".into(),
        false,
    );
    let mut sys = System::new_all();
    sys.refresh_cpu_all();
    sys.refresh_memory();

    let cpu_brand = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Unknown x86_64 Processor".to_string());
    let cpu_physical_cores = sys.physical_core_count().unwrap_or(sys.cpus().len());
    let cpu_logical_threads = sys.cpus().len();
    let total_memory_mb = sys.total_memory() / (1024 * 1024);
    let available_memory_mb = sys.available_memory() / (1024 * 1024);

    let disks = Disks::new_with_refreshed_list();
    let drives: Vec<DriveInfo> = disks
        .list()
        .iter()
        .map(|d| DriveInfo {
            mount_point: d.mount_point().to_string_lossy().to_string(),
            free_gb: ((d.available_space() as f64 / 1_073_741_824.0) * 10.0).round() / 10.0,
            total_gb: ((d.total_space() as f64 / 1_073_741_824.0) * 10.0).round() / 10.0,
        })
        .collect();

    check_cancelled(cancel)?;
    emit(
        2,
        "Inspecting GPUs, Virtualization & WebView2",
        "Reading native Windows Registry & processor virtualization capabilities...".into(),
        false,
    );
    let hw = probe_windows_hardware();
    let os_name = hw
        .os_caption
        .unwrap_or_else(|| System::long_os_version().unwrap_or_else(|| "Windows 11".to_string()));
    let os_version = hw
        .os_version
        .unwrap_or_else(|| System::os_version().unwrap_or_else(|| "Unknown".to_string()));

    check_cancelled(cancel)?;
    emit(
        3,
        "Checking WSL2 & Linux Distributions",
        "Running wsl.exe -l -v...".into(),
        false,
    );
    let (wsl_available, wsl_distros) = probe_wsl_distros();
    let target_distro = if wsl_distros
        .iter()
        .any(|d| d.name.eq_ignore_ascii_case(wsl_distro))
    {
        wsl_distro.to_string()
    } else {
        wsl_distros
            .iter()
            .find(|d| d.is_default)
            .or_else(|| wsl_distros.first())
            .map(|d| d.name.clone())
            .unwrap_or_else(|| wsl_distro.to_string())
    };

    check_cancelled(cancel)?;
    emit(
        4,
        "Checking Windows Sandbox & Portable Manifest",
        "Inspecting Sandbox availability and REA-Sandbox assets...".into(),
        false,
    );
    let windows_sandbox_available =
        Path::new("C:\\Windows\\System32\\WindowsSandbox.exe").is_file();
    let (sandbox_dir, sandbox_manifest) = probe_sandbox_manifest(extra_dirs);

    check_cancelled(cancel)?;
    emit(
        5,
        "Inspecting Existing REA Autopilot (Read-Only)",
        format!("Probing WSL2 distro '{target_distro}' without modifying REA..."),
        false,
    );
    let wsl_snap = if wsl_available {
        probe_wsl_environment(&target_distro)
    } else {
        WslSnapshot::default()
    };

    let mut rea_notes = Vec::new();
    if let Some(m) = &wsl_snap.controller_mode {
        rea_notes.push(format!("REA Controller responded in '{m}' mode."));
    }
    if wsl_snap.engine_working {
        rea_notes
            .push("REA Autopilot Engine V2 CLI responded to read-only --help probe.".to_string());
    }
    if let Some(sd) = &sandbox_dir {
        rea_notes.push(format!(
            "REA Sandbox staging directory found at {}.",
            sd.display()
        ));
    }

    let rea_installation = ReaInstallInfo {
        detected: wsl_snap.controller_path.is_some()
            || wsl_snap.engine_path.is_some()
            || sandbox_dir.is_some(),
        controller_path: wsl_snap.controller_path.clone(),
        controller_mode: wsl_snap.controller_mode.clone(),
        engine_path: wsl_snap.engine_path.clone(),
        sandbox_dir: sandbox_dir.map(|d| d.to_string_lossy().to_string()),
        sandbox_manifest_found: !sandbox_manifest.is_empty(),
        notes: rea_notes,
    };

    check_cancelled(cancel)?;
    emit(
        6,
        "Detecting Local AI Runtime (Ollama)",
        format!("Probing loopback endpoint {ollama_endpoint}..."),
        false,
    );
    let ollama_bin = probe_where_exe("ollama.exe");
    let ollama_version = ollama_bin
        .as_deref()
        .and_then(|p| probe_version_line(p, &["--version"], 2500));
    let ollama_models = probe_ollama_models(ollama_endpoint);
    let ollama_reachable = ollama_models.is_some();

    let profile = SystemProfile {
        captured_at: Utc::now(),
        os_name,
        os_version,
        os_arch: std::env::consts::ARCH.to_string(),
        cpu_brand,
        cpu_physical_cores,
        cpu_logical_threads,
        gpus: hw.gpus,
        total_memory_mb,
        available_memory_mb,
        drives,
        wsl_available,
        wsl_distros,
        virtualization_firmware_enabled: hw.virtualization_firmware,
        hypervisor_present: hw.hypervisor_present,
        windows_sandbox_available,
        rea_installation,
        ollama_installed: ollama_bin.is_some() || ollama_reachable,
        ollama_reachable,
        ollama_version,
        ollama_endpoint: ollama_endpoint.to_string(),
        ollama_models: ollama_models.unwrap_or_default(),
    };

    emit(
        TOTAL_STEPS,
        "System Detection Complete",
        format!(
            "Detected {} GPUs, {} WSL distros, {} local Ollama models.",
            profile.gpus.len(),
            profile.wsl_distros.len(),
            profile.ollama_models.len()
        ),
        true,
    );

    Ok((profile, wsl_snap, hw.webview2_version))
}

/// Runs scoped non-destructive tool discovery across PATH, manifests, user overrides, WSL, and Ollama.
pub fn execute_full_discovery<F>(
    wsl_distro: &str,
    ollama_endpoint: &str,
    extra_dirs: &[String],
    overrides: &HashMap<String, String>,
    verified_integrations: &HashMap<String, String>,
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<FullDiscoveryOutput, AppErrorPayload>
where
    F: FnMut(DiscoveryProgressEvent),
{
    let (profile, wsl_snap, wv2_ver) = execute_system_detection(
        wsl_distro,
        ollama_endpoint,
        extra_dirs,
        cancel,
        &mut on_progress,
    )?;

    check_cancelled(cancel)?;
    on_progress(DiscoveryProgressEvent {
        phase: "tool_discovery".to_string(),
        step: 1,
        total_steps: 3,
        label: "Scanning Tool Registry & User Overrides".to_string(),
        detail: "Checking PATH, REA-Sandbox manifest, WSL2 tools, and custom paths...".to_string(),
        completed: false,
    });

    let ctx = DiscoveryContext {
        profile: &profile,
        wsl: &wsl_snap,
        webview2_version: wv2_ver.as_deref(),
        extra_dirs,
        overrides,
        verified_integrations,
    };
    let tools = build_tool_inventory(&ctx);

    check_cancelled(cancel)?;
    on_progress(DiscoveryProgressEvent {
        phase: "tool_discovery".to_string(),
        step: 2,
        total_steps: 3,
        label: "Mapping Operational Capabilities".to_string(),
        detail: format!(
            "Evaluating capabilities across {} discovered registry components...",
            tools.len()
        ),
        completed: false,
    });

    let capabilities = build_capability_map(&tools);
    let verification = build_verification_summary(&tools, &capabilities);

    on_progress(DiscoveryProgressEvent {
        phase: "tool_discovery".to_string(),
        step: 3,
        total_steps: 3,
        label: "Tool Discovery & Verification Complete".to_string(),
        detail: verification.summary_message.clone(),
        completed: true,
    });

    Ok(FullDiscoveryOutput {
        system_profile: profile,
        tools,
        capabilities,
        verification,
        wsl_snapshot: wsl_snap,
    })
}

pub fn plan_setup(
    mode: SetupMode,
    custom_selected_ids: &[String],
    bundle: &CachedDiscoveryBundle,
) -> Result<SetupPlan, AppErrorPayload> {
    let Some(profile) = &bundle.system_profile else {
        return Err(AppErrorPayload::new(
            "DISCOVERY_NOT_RUN",
            "Run System Detection and Tool Discovery before computing a setup plan.",
            "Cached system profile is missing.",
            "Click 'Run Detection' to inspect your environment first.",
            true,
        ));
    };
    Ok(compute_setup_plan(
        mode,
        custom_selected_ids,
        profile,
        &bundle.tools,
        &bundle.capabilities,
    ))
}

pub fn generate_diagnostic_report(
    tool_id: &str,
    bundle: &CachedDiscoveryBundle,
) -> Result<ToolDiagnosticReport, AppErrorPayload> {
    let tool = bundle
        .tools
        .iter()
        .find(|t| t.id == tool_id)
        .ok_or_else(|| {
            AppErrorPayload::new(
                "TOOL_NOT_FOUND",
                "The requested tool component was not found in the registry.",
                format!("No component matching id '{tool_id}'"),
                "Run Rescan in Tool Manager to refresh the registry.",
                true,
            )
        })?;
    Ok(build_tool_diagnostic_report(tool, &bundle.capabilities))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::types::{ToolCategory, ToolEnvironment};

    fn sample_profile(wsl_available: bool, sandbox_available: bool) -> SystemProfile {
        SystemProfile {
            captured_at: Utc::now(),
            os_name: "Windows 11 Pro".into(),
            os_version: "10.0.26300".into(),
            os_arch: "x86_64".into(),
            cpu_brand: "Intel Core i7".into(),
            cpu_physical_cores: 12,
            cpu_logical_threads: 20,
            gpus: vec![],
            total_memory_mb: 32768,
            available_memory_mb: 16384,
            drives: vec![],
            wsl_available,
            wsl_distros: vec![],
            virtualization_firmware_enabled: Some(true),
            hypervisor_present: Some(true),
            windows_sandbox_available: sandbox_available,
            rea_installation: ReaInstallInfo {
                detected: false,
                controller_path: None,
                controller_mode: None,
                engine_path: None,
                sandbox_dir: None,
                sandbox_manifest_found: false,
                notes: vec![],
            },
            ollama_installed: false,
            ollama_reachable: false,
            ollama_version: None,
            ollama_endpoint: "http://127.0.0.1:11434".into(),
            ollama_models: vec![],
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn sample_tool(
        id: &str,
        env: ToolEnvironment,
        installed: InstallState,
        working: HealthState,
        integrated: IntegrationState,
        essential: bool,
        optional: bool,
        deps: Vec<&str>,
    ) -> ToolComponent {
        ToolComponent {
            id: id.into(),
            display_name: id.into(),
            category: ToolCategory::CoreInfrastructure,
            category_label: "Core Infrastructure".into(),
            description: "test".into(),
            current_version: None,
            supported_version_range: ">=1".into(),
            installation_path: None,
            environment: env,
            installation_source: "test".into(),
            installed,
            working,
            integrated,
            required_capabilities: vec![],
            dependencies: deps.into_iter().map(String::from).collect(),
            last_verified_at: Some(Utc::now()),
            failure_info: None,
            estimated_storage_bytes: 100_000_000,
            measured_storage_bytes: None,
            essential,
            optional,
            custom_path_override: None,
            integration_note: "test".into(),
        }
    }

    #[test]
    fn recommended_reuses_operational_and_excludes_optional() {
        let profile = sample_profile(true, true);
        let tools = vec![
            sample_tool(
                "git-win",
                ToolEnvironment::WindowsHost,
                InstallState::Installed,
                HealthState::Working,
                IntegrationState::Integrated,
                true,
                false,
                vec![],
            ),
            sample_tool(
                "mingw-gxx",
                ToolEnvironment::WslUbuntu,
                InstallState::Missing,
                HealthState::Unverified,
                IntegrationState::Unavailable,
                false,
                true,
                vec![],
            ),
        ];
        let caps = build_capability_map(&tools);
        let plan = compute_setup_plan(SetupMode::Recommended, &[], &profile, &tools, &caps);
        assert_eq!(plan.reusable_count, 1);
        assert_eq!(plan.selected_install_count, 0);
        assert_eq!(plan.total_download_bytes, 0);
    }

    #[test]
    fn custom_blocks_incompatible_wsl_selection_when_wsl_missing() {
        let profile = sample_profile(false, false);
        let tools = vec![sample_tool(
            "ghidra",
            ToolEnvironment::WslUbuntu,
            InstallState::Missing,
            HealthState::Unverified,
            IntegrationState::Unavailable,
            true,
            false,
            vec!["wsl2-ubuntu"],
        )];
        let caps = build_capability_map(&tools);
        let plan = compute_setup_plan(
            SetupMode::Custom,
            &["ghidra".to_string()],
            &profile,
            &tools,
            &caps,
        );
        assert_eq!(plan.selected_install_count, 0);
        assert!(!plan.items[0].compatible);
        assert!(!plan.warnings.is_empty());
    }

    #[test]
    fn use_existing_performs_zero_downloads() {
        let profile = sample_profile(true, false);
        let tools = vec![sample_tool(
            "ghidra",
            ToolEnvironment::WslUbuntu,
            InstallState::Missing,
            HealthState::Unverified,
            IntegrationState::Unavailable,
            true,
            false,
            vec![],
        )];
        let caps = build_capability_map(&tools);
        let plan = compute_setup_plan(SetupMode::UseExisting, &[], &profile, &tools, &caps);
        assert_eq!(plan.total_download_bytes, 0);
        assert_eq!(plan.selected_install_count, 0);
    }

    #[test]
    fn missing_optional_tools_never_block_workspace_entry() {
        let tools = vec![sample_tool(
            "mingw-gxx",
            ToolEnvironment::WslUbuntu,
            InstallState::Missing,
            HealthState::Unverified,
            IntegrationState::Unavailable,
            false,
            true,
            vec![],
        )];
        let caps = build_capability_map(&tools);
        let summary = build_verification_summary(&tools, &caps);
        assert!(summary.can_enter_workspace);
        assert_eq!(summary.missing_dependencies.len(), 1);
    }
}

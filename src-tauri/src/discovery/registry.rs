use crate::discovery::prober::{
    probe_sandbox_manifest, probe_version_line, probe_vs_build_tools, probe_where_exe,
    SandboxManifestEntry, WslSnapshot,
};
use crate::discovery::types::{
    CapabilityMapping, CapabilityStatus, HealthState, InstallState, IntegrationState, SetupMode,
    SetupPlan, SetupPlanItem, SystemProfile, ToolCategory, ToolComponent, ToolDiagnosticReport,
    ToolEnvironment, VerificationSummary,
};
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use uuid::Uuid;

pub struct DiscoveryContext<'a> {
    pub profile: &'a SystemProfile,
    pub wsl: &'a WslSnapshot,
    pub webview2_version: Option<&'a str>,
    pub extra_dirs: &'a [String],
    pub overrides: &'a HashMap<String, String>,
    pub verified_integrations: &'a HashMap<String, String>,
}

fn clean_version(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn check_override_path(tool_id: &str, overrides: &HashMap<String, String>) -> Option<String> {
    overrides
        .get(tool_id)
        .cloned()
        .filter(|p| !p.trim().is_empty())
}

#[allow(clippy::too_many_arguments)]
fn inspect_windows_cli(
    id: &str,
    display_name: &str,
    category: ToolCategory,
    description: &str,
    binary: &str,
    version_args: &[&str],
    supported_range: &str,
    required_capabilities: Vec<String>,
    dependencies: Vec<String>,
    estimated_storage_bytes: u64,
    essential: bool,
    optional: bool,
    integration_when_working: (IntegrationState, &str),
    overrides: &HashMap<String, String>,
) -> ToolComponent {
    let custom_override = check_override_path(id, overrides);
    let detected_path = custom_override.clone().or_else(|| probe_where_exe(binary));

    let now = Utc::now();
    let (installed, working, version, failure_info, source) = match &detected_path {
        Some(p) => {
            let exists = Path::new(p).exists();
            if !exists {
                (
                    InstallState::Missing,
                    HealthState::Broken,
                    None,
                    Some(format!("Configured path does not exist: {p}")),
                    if custom_override.is_some() {
                        "User Custom Path"
                    } else {
                        "Windows PATH"
                    },
                )
            } else {
                let ver = clean_version(probe_version_line(p, version_args, 3000));
                if ver.is_some() {
                    (
                        InstallState::Installed,
                        HealthState::Working,
                        ver,
                        None,
                        if custom_override.is_some() {
                            "User Custom Path"
                        } else {
                            "Windows PATH"
                        },
                    )
                } else {
                    (
                        InstallState::Installed,
                        HealthState::Degraded,
                        None,
                        Some(format!(
                            "Executable found at {p}, but version probe returned no output."
                        )),
                        if custom_override.is_some() {
                            "User Custom Path"
                        } else {
                            "Windows PATH"
                        },
                    )
                }
            }
        }
        None => (
            InstallState::Missing,
            HealthState::Unverified,
            None,
            None,
            "Official Distribution (Not Installed)",
        ),
    };

    let (integrated, integration_note) = if working == HealthState::Working {
        (
            integration_when_working.0,
            integration_when_working.1.to_string(),
        )
    } else if installed == InstallState::Installed {
        (
            IntegrationState::NeedsConfiguration,
            "Installation detected but health check requires attention.".to_string(),
        )
    } else {
        (
            IntegrationState::Unavailable,
            "Component not installed.".to_string(),
        )
    };

    ToolComponent {
        id: id.to_string(),
        display_name: display_name.to_string(),
        category_label: category.display_label().to_string(),
        category,
        description: description.to_string(),
        current_version: version,
        supported_version_range: supported_range.to_string(),
        installation_path: detected_path,
        environment: ToolEnvironment::WindowsHost,
        installation_source: source.to_string(),
        installed,
        working,
        integrated,
        required_capabilities,
        dependencies,
        last_verified_at: Some(now),
        failure_info,
        estimated_storage_bytes,
        measured_storage_bytes: None,
        essential,
        optional,
        custom_path_override: custom_override,
        integration_note,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_wsl_tool(
    id: &str,
    wsl_key: &str,
    display_name: &str,
    category: ToolCategory,
    description: &str,
    supported_range: &str,
    required_capabilities: Vec<String>,
    dependencies: Vec<String>,
    estimated_storage_bytes: u64,
    essential: bool,
    optional: bool,
    integration_when_working: (IntegrationState, &str),
    wsl: &WslSnapshot,
    overrides: &HashMap<String, String>,
) -> ToolComponent {
    let now = Utc::now();
    let custom_override = check_override_path(id, overrides);
    let probe = wsl.tools.get(wsl_key);

    let (installed, working, version, path, failure) = if !wsl.reachable {
        (
            InstallState::Unscanned,
            HealthState::Unverified,
            None,
            custom_override.clone(),
            Some("WSL2 Ubuntu environment is unavailable or not reachable.".to_string()),
        )
    } else if let Some(entry) = probe {
        if entry.installed {
            let health = if entry.working {
                HealthState::Working
            } else {
                HealthState::Degraded
            };
            (
                InstallState::Installed,
                health,
                entry.version.clone(),
                custom_override.clone().or_else(|| entry.path.clone()),
                entry.error.clone(),
            )
        } else {
            (
                InstallState::Missing,
                HealthState::Unverified,
                None,
                custom_override.clone(),
                None,
            )
        }
    } else {
        (
            InstallState::Missing,
            HealthState::Unverified,
            None,
            custom_override.clone(),
            None,
        )
    };

    let (integrated, integration_note) = if working == HealthState::Working {
        (
            integration_when_working.0,
            integration_when_working.1.to_string(),
        )
    } else if installed == InstallState::Installed {
        (
            IntegrationState::NeedsConfiguration,
            "Tool found in WSL2 but verification failed or dependency is missing.".to_string(),
        )
    } else {
        (
            IntegrationState::Unavailable,
            if wsl.reachable {
                "Not installed in WSL2 Ubuntu.".to_string()
            } else {
                "Requires WSL2 Ubuntu.".to_string()
            },
        )
    };

    ToolComponent {
        id: id.to_string(),
        display_name: display_name.to_string(),
        category_label: category.display_label().to_string(),
        category,
        description: description.to_string(),
        current_version: version,
        supported_version_range: supported_range.to_string(),
        installation_path: path,
        environment: ToolEnvironment::WslUbuntu,
        installation_source: if installed == InstallState::Installed {
            "WSL2 Ubuntu Environment".to_string()
        } else {
            "WSL2 Package / Official Release".to_string()
        },
        installed,
        working,
        integrated,
        required_capabilities,
        dependencies,
        last_verified_at: Some(now),
        failure_info: failure,
        estimated_storage_bytes,
        measured_storage_bytes: None,
        essential,
        optional,
        custom_path_override: custom_override,
        integration_note,
    }
}

#[allow(clippy::too_many_arguments)]
fn build_portable_sandbox_tool(
    id: &str,
    manifest_key: &str,
    display_name: &str,
    category: ToolCategory,
    description: &str,
    supported_range: &str,
    required_capabilities: Vec<String>,
    dependencies: Vec<String>,
    estimated_storage_bytes: u64,
    manifest: &HashMap<String, SandboxManifestEntry>,
    overrides: &HashMap<String, String>,
    verified_integrations: &HashMap<String, String>,
) -> ToolComponent {
    let now = Utc::now();
    let custom_override = check_override_path(id, overrides);
    let entry = manifest.get(manifest_key);

    let resolved_path = custom_override
        .clone()
        .or_else(|| entry.and_then(|e| e.path.clone()));

    let version = entry.and_then(|e| e.frida_version.clone().or_else(|| e.version.clone()));
    let measured_bytes = entry.and_then(|e| e.disk_bytes);

    let (installed, working, failure) = match &resolved_path {
        Some(p) if Path::new(p).exists() => (InstallState::Installed, HealthState::Working, None),
        Some(p) => (
            InstallState::Missing,
            HealthState::Broken,
            Some(format!("Manifest or override path not found on disk: {p}")),
        ),
        None => (InstallState::Missing, HealthState::Unverified, None),
    };

    let (integrated, integration_note) = if working == HealthState::Working {
        if let Some(verified_note) = verified_integrations.get(id) {
            (IntegrationState::Integrated, verified_note.clone())
        } else {
            (
                IntegrationState::NotIntegrated,
                "Verified portable tool in REA-Sandbox. Click 'Fix Integration' to bind and verify with Antibits."
                    .to_string(),
            )
        }
    } else {
        (
            IntegrationState::Unavailable,
            "Portable tool not found in REA-Sandbox manifest or custom override.".to_string(),
        )
    };

    ToolComponent {
        id: id.to_string(),
        display_name: display_name.to_string(),
        category_label: category.display_label().to_string(),
        category,
        description: description.to_string(),
        current_version: version,
        supported_version_range: supported_range.to_string(),
        installation_path: resolved_path,
        environment: ToolEnvironment::WindowsSandbox,
        installation_source: if entry.is_some() {
            "REA-Sandbox Portable Manifest".to_string()
        } else {
            "Portable Official Distribution".to_string()
        },
        installed,
        working,
        integrated,
        required_capabilities,
        dependencies,
        last_verified_at: Some(now),
        failure_info: failure,
        estimated_storage_bytes,
        measured_storage_bytes: measured_bytes,
        essential: false,
        optional: true,
        custom_path_override: custom_override,
        integration_note,
    }
}

pub fn build_tool_inventory(ctx: &DiscoveryContext<'_>) -> Vec<ToolComponent> {
    let now = Utc::now();
    let (sandbox_dir, sandbox_manifest) = probe_sandbox_manifest(ctx.extra_dirs);
    let mut tools = Vec::new();

    // --- 1. CORE INFRASTRUCTURE ---
    let wsl_default = ctx
        .profile
        .wsl_distros
        .iter()
        .find(|d| d.is_default)
        .or_else(|| ctx.profile.wsl_distros.first());
    tools.push(ToolComponent {
        id: "wsl2-ubuntu".to_string(),
        display_name: "WSL2 Linux Environment".to_string(),
        category: ToolCategory::CoreInfrastructure,
        category_label: ToolCategory::CoreInfrastructure.display_label().to_string(),
        description: "Windows Subsystem for Linux hosting the independent REA Autopilot engine and Linux toolchains.".to_string(),
        current_version: wsl_default.map(|d| format!("{} (WSL v{}, {})", d.name, d.version, d.state)),
        supported_version_range: "WSL 2 (Ubuntu)".to_string(),
        installation_path: probe_where_exe("wsl.exe"),
        environment: ToolEnvironment::WindowsHost,
        installation_source: "Windows Optional Feature".to_string(),
        installed: if ctx.profile.wsl_available { InstallState::Installed } else { InstallState::Missing },
        working: if ctx.wsl.reachable { HealthState::Working } else if ctx.profile.wsl_available { HealthState::Degraded } else { HealthState::Unverified },
        integrated: if ctx.wsl.reachable { IntegrationState::Integrated } else { IntegrationState::NeedsConfiguration },
        required_capabilities: vec!["wsl-bridge".into(), "rea-control-plane".into(), "static-analysis".into()],
        dependencies: vec![],
        last_verified_at: Some(now),
        failure_info: if ctx.wsl.reachable { None } else { Some("Unable to query WSL2 Ubuntu distribution.".to_string()) },
        estimated_storage_bytes: 0,
        measured_storage_bytes: None,
        essential: true,
        optional: false,
        custom_path_override: None,
        integration_note: if ctx.wsl.reachable {
            "Read-only fixed-argv WSL2 probing verified.".to_string()
        } else {
            "WSL2 distribution could not be probed.".to_string()
        },
    });

    let ctrl_override = check_override_path("rea-controller", ctx.overrides);
    let ctrl_path = ctrl_override
        .clone()
        .or_else(|| ctx.wsl.controller_path.clone());
    tools.push(ToolComponent {
        id: "rea-controller".to_string(),
        display_name: "REA Control Plane (Read-Only)".to_string(),
        category: ToolCategory::CoreInfrastructure,
        category_label: ToolCategory::CoreInfrastructure.display_label().to_string(),
        description: "Hardened privilege-separated REA controller enforcing hash-bound analysis and execution gates.".to_string(),
        current_version: ctx.wsl.controller_mode.as_ref().map(|m| format!("V4 ({m})")),
        supported_version_range: ">= 4.0".to_string(),
        installation_path: ctrl_path.clone(),
        environment: ToolEnvironment::WslUbuntu,
        installation_source: "Existing REA Installation".to_string(),
        installed: if ctrl_path.is_some() { InstallState::Installed } else { InstallState::Missing },
        working: if ctx.wsl.controller_working { HealthState::Working } else if ctrl_path.is_some() { HealthState::Degraded } else { HealthState::Unverified },
        integrated: if ctx.wsl.controller_working { IntegrationState::Integrated } else { IntegrationState::Unavailable },
        required_capabilities: vec!["rea-control-plane".into()],
        dependencies: vec!["wsl2-ubuntu".into(), "python-wsl".into()],
        last_verified_at: Some(now),
        failure_info: if ctx.wsl.controller_working || ctrl_path.is_none() { None } else { Some("controller.py status check did not succeed.".to_string()) },
        estimated_storage_bytes: 0,
        measured_storage_bytes: None,
        essential: true,
        optional: false,
        custom_path_override: ctrl_override,
        integration_note: "Integrated via fixed-argv read-only WSL2 bridge (--exec). Existing REA Controller remains unmodified.".to_string(),
    });

    let eng_override = check_override_path("rea-autopilot-engine", ctx.overrides);
    let eng_path = eng_override.clone().or_else(|| ctx.wsl.engine_path.clone());
    tools.push(ToolComponent {
        id: "rea-autopilot-engine".to_string(),
        display_name: "REA Autopilot Engine V2".to_string(),
        category: ToolCategory::CoreInfrastructure,
        category_label: ToolCategory::CoreInfrastructure.display_label().to_string(),
        description: "Independent resumable operational CLI engine for discovery, analysis, reconstruction, and verification.".to_string(),
        current_version: if ctx.wsl.engine_working { Some("V2 Operational CLI".to_string()) } else { None },
        supported_version_range: ">= 2.0".to_string(),
        installation_path: eng_path.clone(),
        environment: ToolEnvironment::WslUbuntu,
        installation_source: "Existing REA Installation".to_string(),
        installed: if eng_path.is_some() { InstallState::Installed } else { InstallState::Missing },
        working: if ctx.wsl.engine_working { HealthState::Working } else if eng_path.is_some() { HealthState::Degraded } else { HealthState::Unverified },
        integrated: if ctx.wsl.engine_working { IntegrationState::Integrated } else { IntegrationState::Unavailable },
        required_capabilities: vec!["static-analysis".into(), "build-verification".into()],
        dependencies: vec!["wsl2-ubuntu".into(), "python-wsl".into(), "rea-controller".into()],
        last_verified_at: Some(now),
        failure_info: None,
        estimated_storage_bytes: 0,
        measured_storage_bytes: None,
        essential: true,
        optional: false,
        custom_path_override: eng_override,
        integration_note: "Integrated via read-only Engine Bridge & Phase 5 Job Pipeline without modifying REA Autopilot.".to_string(),
    });

    // --- 2. ANALYSIS ---
    let rea_bridge_ready = ctx.wsl.reachable && ctx.wsl.engine_working;
    let ghidra_int = if ctx.verified_integrations.contains_key("ghidra") || rea_bridge_ready {
        (
            IntegrationState::Integrated,
            "Integrated via live WSL2 REA Autopilot V2 static-analysis bridge.",
        )
    } else {
        (
            IntegrationState::NotIntegrated,
            "Verified in WSL2; click 'Fix Integration' to bind with REA Autopilot V2.",
        )
    };
    let mut ghidra = build_wsl_tool(
        "ghidra",
        "ghidra",
        "Ghidra Static Analysis Suite",
        ToolCategory::Analysis,
        "Headless static binary analysis and decompilation backend invoked through REA.",
        ">= 11.1, < 13.0",
        vec!["static-analysis".into()],
        vec!["wsl2-ubuntu".into(), "java-wsl".into()],
        520 * 1024 * 1024,
        true,
        false,
        ghidra_int,
        ctx.wsl,
        ctx.overrides,
    );
    if let Some(sec) = &ctx.wsl.ghidra_secondary {
        ghidra.integration_note = format!(
            "Primary Ghidra integrated via REA Autopilot V2 (secondary installation also present at {sec})."
        );
    }
    tools.push(ghidra);

    let rea_cli_int = if ctx.verified_integrations.contains_key("rea-cli") || rea_bridge_ready {
        (
            IntegrationState::Integrated,
            "Integrated via live WSL2 REA Engine Bridge & MCP workflows.",
        )
    } else {
        (
            IntegrationState::NotIntegrated,
            "Verified in WSL2; click 'Fix Integration' to bind with REA Engine Bridge.",
        )
    };
    tools.push(build_wsl_tool(
        "rea-cli",
        "rea_cli",
        "REA Agents CLI",
        ToolCategory::Analysis,
        "REA command-line interface and MCP bridge to Ghidra.",
        ">= 6.0",
        vec!["static-analysis".into()],
        vec!["wsl2-ubuntu".into(), "node-wsl".into(), "ghidra".into()],
        85 * 1024 * 1024,
        true,
        false,
        rea_cli_int,
        ctx.wsl,
        ctx.overrides,
    ));

    tools.push(build_portable_sandbox_tool(
        "diec",
        "diec",
        "Detect It Easy (diec)",
        ToolCategory::Analysis,
        "PE packer, compiler, linker, and installer signature detector.",
        ">= 3.0",
        vec!["pe-inspection".into()],
        vec![],
        80 * 1024 * 1024,
        &sandbox_manifest,
        ctx.overrides,
        ctx.verified_integrations,
    ));

    // --- 3. DEVELOPMENT ---
    tools.push(inspect_windows_cli(
        "git-win",
        "Git (Windows)",
        ToolCategory::Development,
        "Version control system for Antibits workspaces and clean-room source repositories.",
        "git.exe",
        &["--version"],
        ">= 2.30",
        vec!["dev-workspace".into()],
        vec![],
        120 * 1024 * 1024,
        true,
        false,
        (
            IntegrationState::Integrated,
            "Available on Windows host PATH.",
        ),
        ctx.overrides,
    ));

    tools.push(inspect_windows_cli(
        "node-win",
        "Node.js (Windows)",
        ToolCategory::Development,
        "JavaScript/TypeScript runtime for desktop frontend tooling and scripts.",
        "node.exe",
        &["--version"],
        ">= 20.0",
        vec!["dev-workspace".into()],
        vec![],
        95 * 1024 * 1024,
        false,
        true,
        (
            IntegrationState::Integrated,
            "Verified on Windows host PATH.",
        ),
        ctx.overrides,
    ));

    tools.push(inspect_windows_cli(
        "python-win",
        "Python (Windows Host)",
        ToolCategory::Development,
        "Windows Python runtime for host helper scripts and tooling.",
        "python.exe",
        &["--version"],
        ">= 3.10",
        vec!["dev-workspace".into()],
        vec![],
        110 * 1024 * 1024,
        false,
        true,
        (
            IntegrationState::Integrated,
            "Verified on Windows host PATH.",
        ),
        ctx.overrides,
    ));

    tools.push(build_wsl_tool(
        "python-wsl",
        "python_wsl",
        "Python 3 (WSL2 Ubuntu)",
        ToolCategory::Development,
        "Primary Python runtime required by REA Controller and REA Autopilot Engine V2.",
        ">= 3.10",
        vec!["rea-control-plane".into(), "static-analysis".into()],
        vec!["wsl2-ubuntu".into()],
        90 * 1024 * 1024,
        true,
        false,
        (
            IntegrationState::Integrated,
            "Verified operational for WSL2 probes.",
        ),
        ctx.wsl,
        ctx.overrides,
    ));

    tools.push(build_wsl_tool(
        "node-wsl",
        "node_wsl",
        "Node.js (WSL2 Ubuntu)",
        ToolCategory::Development,
        "Node.js runtime inside WSL2 supporting REA Agents CLI and OpenCode.",
        ">= 20.0",
        vec!["static-analysis".into()],
        vec!["wsl2-ubuntu".into()],
        90 * 1024 * 1024,
        true,
        false,
        if ctx.verified_integrations.contains_key("node-wsl") || rea_bridge_ready {
            (
                IntegrationState::Integrated,
                "Integrated inside WSL2 supporting REA Agents CLI and OpenCode.",
            )
        } else {
            (
                IntegrationState::NotIntegrated,
                "Verified in WSL2; click 'Fix Integration' to bind with REA Agents.",
            )
        },
        ctx.wsl,
        ctx.overrides,
    ));

    tools.push(build_wsl_tool(
        "opencode-cli",
        "opencode_cli",
        "OpenCode CLI",
        ToolCategory::Development,
        "Tier-1 local MCP agent runner used by REA Autopilot static analysis workflows.",
        ">= 1.0",
        vec!["static-analysis".into()],
        vec!["wsl2-ubuntu".into(), "ollama-runtime".into()],
        65 * 1024 * 1024,
        false,
        true,
        if ctx.verified_integrations.contains_key("opencode-cli") || rea_bridge_ready {
            (
                IntegrationState::Integrated,
                "Integrated via live WSL2 REA Autopilot V2 pipeline.",
            )
        } else {
            (
                IntegrationState::NotIntegrated,
                "Verified in WSL2; click 'Fix Integration' to bind with REA Autopilot.",
            )
        },
        ctx.wsl,
        ctx.overrides,
    ));

    // --- 4. COMPILATION ---
    tools.push(inspect_windows_cli(
        "rust-cargo",
        "Rust & Cargo (Windows)",
        ToolCategory::Compilation,
        "Native systems compiler toolchain powering Antibits backend builds.",
        "rustc.exe",
        &["--version"],
        ">= 1.80",
        vec!["native-build".into()],
        vec![],
        900 * 1024 * 1024,
        false,
        true,
        (
            IntegrationState::Integrated,
            "Verified on Windows host PATH.",
        ),
        ctx.overrides,
    ));

    let vs_bt = probe_vs_build_tools();
    tools.push(ToolComponent {
        id: "vs-build-tools".to_string(),
        display_name: "Visual Studio C++ Build Tools".to_string(),
        category: ToolCategory::Compilation,
        category_label: ToolCategory::Compilation.display_label().to_string(),
        description: "Microsoft MSVC linker and Windows SDK required for native Windows C/C++/Rust compilation.".to_string(),
        current_version: vs_bt.as_ref().map(|(n, _)| n.clone()),
        supported_version_range: "VS 2022+".to_string(),
        installation_path: vs_bt.as_ref().map(|(_, p)| p.clone()),
        environment: ToolEnvironment::WindowsHost,
        installation_source: "Visual Studio Installer".to_string(),
        installed: if vs_bt.is_some() { InstallState::Installed } else { InstallState::Missing },
        working: if vs_bt.is_some() { HealthState::Working } else { HealthState::Unverified },
        integrated: if vs_bt.is_some() { IntegrationState::Integrated } else { IntegrationState::Unavailable },
        required_capabilities: vec!["native-build".into()],
        dependencies: vec![],
        last_verified_at: Some(now),
        failure_info: None,
        estimated_storage_bytes: 3_500_000_000,
        measured_storage_bytes: None,
        essential: false,
        optional: true,
        custom_path_override: check_override_path("vs-build-tools", ctx.overrides),
        integration_note: if vs_bt.is_some() {
            "Detected via vswhere.exe.".to_string()
        } else {
            "Not detected via Visual Studio Installer.".to_string()
        },
    });

    tools.push(build_wsl_tool(
        "cmake-wsl",
        "cmake_wsl",
        "CMake (WSL2)",
        ToolCategory::Compilation,
        "Cross-platform build system generator used by REA clean-room build pipelines.",
        ">= 3.24",
        vec!["build-verification".into()],
        vec!["wsl2-ubuntu".into()],
        45 * 1024 * 1024,
        false,
        true,
        if ctx.verified_integrations.contains_key("cmake-wsl") || rea_bridge_ready {
            (
                IntegrationState::Integrated,
                "Integrated via live WSL2 REA build-verification pipeline.",
            )
        } else {
            (
                IntegrationState::NotIntegrated,
                "Verified in WSL2; click 'Fix Integration' to bind with REA build verification.",
            )
        },
        ctx.wsl,
        ctx.overrides,
    ));

    tools.push(build_wsl_tool(
        "ninja-wsl",
        "ninja_wsl",
        "Ninja Build (WSL2)",
        ToolCategory::Compilation,
        "High-speed build backend paired with CMake in REA build adapters.",
        ">= 1.11",
        vec!["build-verification".into()],
        vec!["wsl2-ubuntu".into()],
        5 * 1024 * 1024,
        false,
        true,
        if ctx.verified_integrations.contains_key("ninja-wsl") || rea_bridge_ready {
            (
                IntegrationState::Integrated,
                "Integrated via live WSL2 REA build-verification pipeline.",
            )
        } else {
            (
                IntegrationState::NotIntegrated,
                "Verified in WSL2; click 'Fix Integration' to bind with CMake & REA.",
            )
        },
        ctx.wsl,
        ctx.overrides,
    ));

    tools.push(build_wsl_tool(
        "mingw-gcc",
        "mingw_gcc",
        "MinGW-w64 C Cross-Compiler",
        ToolCategory::Compilation,
        "x86_64-w64-mingw32-gcc cross-compiler generating Windows PE32+ binaries from WSL2.",
        ">= 12.0",
        vec!["build-verification".into()],
        vec!["wsl2-ubuntu".into()],
        180 * 1024 * 1024,
        false,
        true,
        if ctx.verified_integrations.contains_key("mingw-gcc") || rea_bridge_ready {
            (
                IntegrationState::Integrated,
                "Integrated via live WSL2 REA cross-compilation toolchain audit.",
            )
        } else {
            (
                IntegrationState::NotIntegrated,
                "Verified in WSL2; click 'Fix Integration' to bind for PE32+ C builds.",
            )
        },
        ctx.wsl,
        ctx.overrides,
    ));

    tools.push(build_wsl_tool(
        "mingw-gxx",
        "mingw_gxx",
        "MinGW-w64 C++ Cross-Compiler (Optional)",
        ToolCategory::Compilation,
        "Optional x86_64-w64-mingw32-g++ compiler for C++ reconstruction targets.",
        ">= 12.0",
        vec!["cpp-cross-compile".into()],
        vec!["wsl2-ubuntu".into(), "mingw-gcc".into()],
        190 * 1024 * 1024,
        false,
        true,
        if ctx.verified_integrations.contains_key("mingw-gxx") || rea_bridge_ready {
            (
                IntegrationState::Integrated,
                "Integrated for optional C++ cross-compilation in WSL2.",
            )
        } else {
            (
                IntegrationState::NotIntegrated,
                "Optional C++ cross-compiler; click 'Fix Integration' once installed.",
            )
        },
        ctx.wsl,
        ctx.overrides,
    ));

    // --- 5. DIAGNOSTICS ---
    tools.push(build_portable_sandbox_tool(
        "procmon64",
        "procmon",
        "Sysinternals Procmon64",
        ToolCategory::Diagnostics,
        "File, registry, process, and module activity monitor for isolated Sandbox runs.",
        ">= 4.0",
        vec!["dynamic-tracing".into()],
        vec!["windows-sandbox".into()],
        20 * 1024 * 1024,
        &sandbox_manifest,
        ctx.overrides,
        ctx.verified_integrations,
    ));

    let wpr_path = probe_where_exe("wpr.exe");
    let wpr_integrated = wpr_path.is_some() && ctx.verified_integrations.contains_key("etw-wpr");
    tools.push(ToolComponent {
        id: "etw-wpr".to_string(),
        display_name: "Windows Performance Recorder (ETW/WPR)".to_string(),
        category: ToolCategory::Diagnostics,
        category_label: ToolCategory::Diagnostics.display_label().to_string(),
        description: "Built-in Windows Event Tracing (ETW) profiling suite.".to_string(),
        current_version: if wpr_path.is_some() {
            Some("Windows Built-in".to_string())
        } else {
            None
        },
        supported_version_range: "Windows 11".to_string(),
        installation_path: wpr_path.clone(),
        environment: ToolEnvironment::WindowsHost,
        installation_source: "Windows Operating System".to_string(),
        installed: if wpr_path.is_some() {
            InstallState::Installed
        } else {
            InstallState::Missing
        },
        working: if wpr_path.is_some() {
            HealthState::Working
        } else {
            HealthState::Unverified
        },
        integrated: if wpr_integrated {
            IntegrationState::Integrated
        } else if wpr_path.is_some() {
            IntegrationState::NotIntegrated
        } else {
            IntegrationState::Unavailable
        },
        required_capabilities: vec!["dynamic-tracing".into()],
        dependencies: vec![],
        last_verified_at: Some(now),
        failure_info: None,
        estimated_storage_bytes: 0,
        measured_storage_bytes: None,
        essential: false,
        optional: true,
        custom_path_override: None,
        integration_note: if let Some(n) = ctx.verified_integrations.get("etw-wpr") {
            n.clone()
        } else {
            "Built-in OS diagnostic utility. Click 'Fix Integration' to verify and bind ETW/WPR."
                .to_string()
        },
    });

    // --- 6. TESTING ---
    tools.push(build_portable_sandbox_tool(
        "frida-portable",
        "frida_portable",
        "Frida Portable Instrumentation",
        ToolCategory::Testing,
        "Offline portable Python + Frida runtime for isolated Sandbox dynamic tracing.",
        ">= 16.0",
        vec!["dynamic-tracing".into()],
        vec!["windows-sandbox".into()],
        215 * 1024 * 1024,
        &sandbox_manifest,
        ctx.overrides,
        ctx.verified_integrations,
    ));

    // --- 7. VIRTUALIZATION ---
    let sandbox_exe = Path::new("C:\\Windows\\System32\\WindowsSandbox.exe");
    let sandbox_verified_int = ctx.profile.windows_sandbox_available
        && ctx.verified_integrations.contains_key("windows-sandbox");
    tools.push(ToolComponent {
        id: "windows-sandbox".to_string(),
        display_name: "Windows Sandbox".to_string(),
        category: ToolCategory::Virtualization,
        category_label: ToolCategory::Virtualization.display_label().to_string(),
        description:
            "Disposable hardware-isolated Windows environment for safe behavioral verification."
                .to_string(),
        current_version: if ctx.profile.windows_sandbox_available {
            Some(format!(
                "Windows 11 Built-in{}",
                sandbox_dir
                    .as_ref()
                    .map(|d| format!(" (Assets: {})", d.display()))
                    .unwrap_or_default()
            ))
        } else {
            None
        },
        supported_version_range: "Windows 11 Pro / Enterprise".to_string(),
        installation_path: if sandbox_exe.exists() {
            Some(sandbox_exe.to_string_lossy().to_string())
        } else {
            None
        },
        environment: ToolEnvironment::WindowsSandbox,
        installation_source: "Windows Optional Feature".to_string(),
        installed: if ctx.profile.windows_sandbox_available {
            InstallState::Installed
        } else {
            InstallState::Missing
        },
        working: if ctx.profile.windows_sandbox_available
            && ctx.profile.hypervisor_present != Some(false)
        {
            HealthState::Working
        } else if ctx.profile.windows_sandbox_available {
            HealthState::Degraded
        } else {
            HealthState::Unverified
        },
        integrated: if sandbox_verified_int {
            IntegrationState::Integrated
        } else if ctx.profile.windows_sandbox_available && sandbox_dir.is_some() {
            IntegrationState::NotIntegrated
        } else if ctx.profile.windows_sandbox_available {
            IntegrationState::NeedsConfiguration
        } else {
            IntegrationState::Unavailable
        },
        required_capabilities: vec!["isolated-sandbox".into(), "dynamic-tracing".into()],
        dependencies: vec![],
        last_verified_at: Some(now),
        failure_info: if ctx.profile.windows_sandbox_available {
            None
        } else {
            Some(
                "WindowsSandbox.exe not found. Enable the Windows Sandbox optional feature."
                    .to_string(),
            )
        },
        estimated_storage_bytes: 0,
        measured_storage_bytes: None,
        essential: false,
        optional: true,
        custom_path_override: check_override_path("windows-sandbox", ctx.overrides),
        integration_note: if let Some(n) = ctx.verified_integrations.get("windows-sandbox") {
            n.clone()
        } else {
            "Hardware-isolated sandbox ready. Click 'Fix Integration' to bind REA-Sandbox assets & approval gate."
                .to_string()
        },
    });

    // --- 8. AI MODELS & RUNTIME ---
    tools.push(ToolComponent {
        id: "ollama-runtime".to_string(),
        display_name: "Ollama Local AI Runtime".to_string(),
        category: ToolCategory::AiModels,
        category_label: ToolCategory::AiModels.display_label().to_string(),
        description:
            "Local GPU-accelerated LLM serving runtime bound strictly to loopback (127.0.0.1)."
                .to_string(),
        current_version: ctx.profile.ollama_version.clone(),
        supported_version_range: ">= 0.20".to_string(),
        installation_path: check_override_path("ollama-runtime", ctx.overrides)
            .or_else(|| probe_where_exe("ollama.exe")),
        environment: ToolEnvironment::WindowsHost,
        installation_source: "Local Ollama Installation".to_string(),
        installed: if ctx.profile.ollama_installed {
            InstallState::Installed
        } else {
            InstallState::Missing
        },
        working: if ctx.profile.ollama_reachable {
            HealthState::Working
        } else if ctx.profile.ollama_installed {
            HealthState::Degraded
        } else {
            HealthState::Unverified
        },
        integrated: if ctx.profile.ollama_reachable {
            IntegrationState::Integrated
        } else if ctx.profile.ollama_installed {
            IntegrationState::NeedsConfiguration
        } else {
            IntegrationState::Unavailable
        },
        required_capabilities: vec!["local-ai".into()],
        dependencies: vec![],
        last_verified_at: Some(now),
        failure_info: if ctx.profile.ollama_installed && !ctx.profile.ollama_reachable {
            Some(format!(
                "Ollama binary installed, but {} is not currently listening.",
                ctx.profile.ollama_endpoint
            ))
        } else {
            None
        },
        estimated_storage_bytes: 450 * 1024 * 1024,
        measured_storage_bytes: None,
        essential: false,
        optional: true,
        custom_path_override: check_override_path("ollama-runtime", ctx.overrides),
        integration_note: if ctx.profile.ollama_reachable {
            format!(
                "Integrated over local loopback ({}) serving {} existing model(s) with zero auto-downloads.",
                ctx.profile.ollama_endpoint,
                ctx.profile.ollama_models.len()
            )
        } else {
            "Start local Ollama service ('ollama serve') to connect the local AI Assistant.".to_string()
        },
    });

    // Dynamically register actually discovered local Ollama models (never installs models automatically!)
    for model in &ctx.profile.ollama_models {
        let model_id = format!(
            "ollama-model-{}",
            model
                .name
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                })
                .collect::<String>()
        );
        let detail = match (&model.parameter_size, &model.quantization) {
            (Some(p), Some(q)) => format!("{p} · {q}"),
            (Some(p), None) => p.clone(),
            _ => "Local Ollama Model".to_string(),
        };
        tools.push(ToolComponent {
            id: model_id,
            display_name: format!("Local Model: {}", model.name),
            category: ToolCategory::AiModels,
            category_label: ToolCategory::AiModels.display_label().to_string(),
            description: format!(
                "Installed local Ollama model ({detail}). Reused without re-downloading."
            ),
            current_version: Some(detail),
            supported_version_range: "Local GGUF / Ollama".to_string(),
            installation_path: Some(ctx.profile.ollama_endpoint.clone()),
            environment: ToolEnvironment::WindowsHost,
            installation_source: "Existing Ollama Registry".to_string(),
            installed: InstallState::Installed,
            working: HealthState::Working,
            integrated: IntegrationState::Integrated,
            required_capabilities: vec!["local-ai".into()],
            dependencies: vec!["ollama-runtime".into()],
            last_verified_at: Some(now),
            failure_info: None,
            estimated_storage_bytes: model.size_bytes,
            measured_storage_bytes: Some(model.size_bytes),
            essential: false,
            optional: true,
            custom_path_override: None,
            integration_note:
                "Discovered via local Ollama /api/tags and available in the Local AI Assistant (never auto-downloaded)."
                    .to_string(),
        });
    }

    // --- 9. RUNTIME DEPENDENCIES ---
    tools.push(build_wsl_tool(
        "java-wsl",
        "java_wsl",
        "OpenJDK / Java (WSL2)",
        ToolCategory::RuntimeDependencies,
        "Java Virtual Machine inside WSL2 required by Ghidra headless analysis.",
        ">= 21.0",
        vec!["static-analysis".into()],
        vec!["wsl2-ubuntu".into()],
        320 * 1024 * 1024,
        true,
        false,
        (
            IntegrationState::Integrated,
            "Verified operational for Ghidra inside WSL2.",
        ),
        ctx.wsl,
        ctx.overrides,
    ));

    tools.push(ToolComponent {
        id: "webview2-runtime".to_string(),
        display_name: "Microsoft Edge WebView2 Runtime".to_string(),
        category: ToolCategory::RuntimeDependencies,
        category_label: ToolCategory::RuntimeDependencies
            .display_label()
            .to_string(),
        description: "Native Windows desktop rendering runtime powering Antibits UI.".to_string(),
        current_version: ctx.webview2_version.map(str::to_string),
        supported_version_range: ">= 120.0".to_string(),
        installation_path: Some("Windows System Registry (EdgeUpdate)".to_string()),
        environment: ToolEnvironment::HostEmbedded,
        installation_source: "Microsoft Windows / Edge".to_string(),
        installed: if ctx.webview2_version.is_some() {
            InstallState::Installed
        } else {
            InstallState::Unscanned
        },
        working: HealthState::Working,
        integrated: IntegrationState::Integrated,
        required_capabilities: vec!["desktop-ui".into()],
        dependencies: vec![],
        last_verified_at: Some(now),
        failure_info: None,
        estimated_storage_bytes: 0,
        measured_storage_bytes: None,
        essential: true,
        optional: false,
        custom_path_override: None,
        integration_note: "Actively hosting this Antibits desktop session.".to_string(),
    });

    tools.push(ToolComponent {
        id: "sqlite-bundled".to_string(),
        display_name: "SQLite Embedded Database".to_string(),
        category: ToolCategory::RuntimeDependencies,
        category_label: ToolCategory::RuntimeDependencies.display_label().to_string(),
        description: "Bundled local relational store for settings, cached discovery, and versioned migrations.".to_string(),
        current_version: Some(rusqlite::version().to_string()),
        supported_version_range: ">= 3.40".to_string(),
        installation_path: Some("Embedded in antibits.exe".to_string()),
        environment: ToolEnvironment::HostEmbedded,
        installation_source: "Bundled Native Crate (rusqlite)".to_string(),
        installed: InstallState::Installed,
        working: HealthState::Working,
        integrated: IntegrationState::Integrated,
        required_capabilities: vec!["local-persistence".into()],
        dependencies: vec![],
        last_verified_at: Some(now),
        failure_info: None,
        estimated_storage_bytes: 0,
        measured_storage_bytes: None,
        essential: true,
        optional: false,
        custom_path_override: None,
        integration_note: format!(
            "Active in WAL mode with schema migration v{} + SHA-256 audit hash chain applied.",
            crate::database::CURRENT_SCHEMA_VERSION
        ),
    });

    // --- 10. UTILITIES ---
    tools.push(inspect_windows_cli(
        "winget",
        "Windows Package Manager (winget)",
        ToolCategory::Utilities,
        "Official Windows package manager used for trusted SHA-256 verified package acquisition.",
        "winget.exe",
        &["--version"],
        ">= 1.6",
        vec!["package-acquisition".into()],
        vec![],
        0,
        false,
        true,
        (
            IntegrationState::Integrated,
            "Integrated with Dependency Manager for allowlisted official package acquisition and SHA-256 manifest verification.",
        ),
        ctx.overrides,
    ));

    tools
}

pub fn build_capability_map(tools: &[ToolComponent]) -> Vec<CapabilityMapping> {
    let by_id: HashMap<&str, &ToolComponent> = tools.iter().map(|t| (t.id.as_str(), t)).collect();
    let is_working = |id: &str| {
        by_id
            .get(id)
            .map(|t| t.installed == InstallState::Installed && t.working == HealthState::Working)
            .unwrap_or(false)
    };
    let is_integrated = |id: &str| {
        by_id
            .get(id)
            .map(|t| t.integrated == IntegrationState::Integrated)
            .unwrap_or(false)
    };

    type CapabilityTuple<'a> = (&'a str, &'a str, &'a str, Vec<&'a str>, Option<&'a str>);
    let defs: Vec<CapabilityTuple<'_>> = vec![
        (
            "desktop-shell",
            "Desktop Workspace & Local Persistence",
            "Native Tauri 2 UI shell, local SQLite storage, and read-only path validation.",
            vec!["webview2-runtime", "sqlite-bundled"],
            None,
        ),
        (
            "wsl-env-probe",
            "WSL2 Environment Inspection",
            "Non-destructive fixed-argv read-only inspection of WSL2 Ubuntu toolchains.",
            vec!["wsl2-ubuntu", "python-wsl"],
            None,
        ),
        (
            "rea-control-plane",
            "REA Control Plane & Read-Only Job Inspection",
            "Querying REA Controller status, validated paths, and read-only job state.",
            vec!["wsl2-ubuntu", "rea-controller"],
            Some("Connected via fixed-argv read-only WSL2 Engine Bridge."),
        ),
        (
            "static-analysis",
            "Gated Static Binary Analysis (REA + Ghidra)",
            "Headless PE inspection and decompilation via REA Agents CLI and Ghidra.",
            vec![
                "wsl2-ubuntu",
                "rea-autopilot-engine",
                "rea-cli",
                "ghidra",
                "java-wsl",
            ],
            Some("Connected via live WSL2 REA Autopilot V2 Engine Bridge & Job Pipeline."),
        ),
        (
            "pe-signature-inspection",
            "PE Packer & Compiler Detection (DIE + Offline Math Core)",
            "Read-only binary signature & mathematical entropy analysis using Detect It Easy (diec) and Antibits Pure-Rust PE Core.",
            vec!["diec"],
            Some("Bound via REA-Sandbox integration & Antibits Offline Math Inspector."),
        ),
        (
            "isolated-sandbox",
            "Isolated Behavioral Verification (Windows Sandbox)",
            "Disposable hardware-isolated Windows Sandbox comparative execution.",
            vec!["windows-sandbox"],
            Some("Hardware-isolated Windows Sandbox governed by explicit approval gates."),
        ),
        (
            "dynamic-tracing",
            "Sandbox Dynamic Tracing (Procmon / Frida / ETW)",
            "Process, file, registry, and instrumentation capture inside Windows Sandbox.",
            vec!["windows-sandbox", "procmon64", "frida-portable", "etw-wpr"],
            Some("Supervised sandbox tracing assets bound via Tool Manager One-Click Fix."),
        ),
        (
            "build-verification",
            "Clean-Room Build Verification (CMake + Ninja + MinGW)",
            "Reproducible PE32+ cross-compilation and host unit verification in WSL2.",
            vec!["wsl2-ubuntu", "cmake-wsl", "ninja-wsl", "mingw-gcc"],
            Some("Connected via live WSL2 REA toolchain audit & build verification bridge."),
        ),
        (
            "local-ai",
            "Local AI Assistant (Ollama Loopback)",
            "On-device local LLM inference with zero cloud upload by default.",
            vec!["ollama-runtime"],
            Some("Active local Ollama loopback client with streaming & untrusted-data isolation."),
        ),
        (
            "trusted-package-acquisition",
            "Trusted Dependency Acquisition & Repair (winget / WSL APT)",
            "Allowlisted official package acquisition with SHA-256/GPG verification, least-privilege elevation, and non-destructive repair.",
            vec!["winget"],
            Some("Active in Tool Manager -> Dependency Manager (never reinstalls verified tools)."),
        ),
    ];

    defs.into_iter()
        .map(|(id, name, desc, reqs, phase_note)| {
            let missing: Vec<String> = reqs
                .iter()
                .filter(|rid| !is_working(rid))
                .map(|s| (*s).to_string())
                .collect();

            let status = if !missing.is_empty() {
                if missing.len() == reqs.len() {
                    CapabilityStatus::Unavailable
                } else {
                    CapabilityStatus::Degraded
                }
            } else if reqs.iter().all(|rid| is_integrated(rid)) {
                CapabilityStatus::Available
            } else {
                CapabilityStatus::PendingBridge
            };

            CapabilityMapping {
                id: id.to_string(),
                name: name.to_string(),
                description: desc.to_string(),
                status,
                required_tool_ids: reqs.into_iter().map(String::from).collect(),
                missing_tool_ids: missing,
                phase_note: phase_note.map(String::from),
            }
        })
        .collect()
}

/// Computes Recommended, Custom, or Use Existing setup plan with dependency & compatibility checks.
pub fn compute_setup_plan(
    mode: SetupMode,
    custom_selected_ids: &[String],
    profile: &SystemProfile,
    tools: &[ToolComponent],
    capabilities: &[CapabilityMapping],
) -> SetupPlan {
    let custom_set: HashSet<&str> = custom_selected_ids.iter().map(String::as_str).collect();
    let by_id: HashMap<&str, &ToolComponent> = tools.iter().map(|t| (t.id.as_str(), t)).collect();

    let mut items = Vec::new();
    let mut reusable_count = 0usize;
    let mut missing_essential_count = 0usize;
    let mut selected_install_count = 0usize;
    let mut total_download_bytes = 0u64;
    let mut total_install_bytes = 0u64;
    let mut warnings = Vec::new();

    for tool in tools {
        let already_ok =
            tool.installed == InstallState::Installed && tool.working == HealthState::Working;
        if already_ok {
            reusable_count += 1;
        }
        if tool.essential && !already_ok {
            missing_essential_count += 1;
        }

        // Compatibility checks (Section 06 Step 4B — prevent incompatible combinations)
        let (compatible, incompat_reason) =
            if tool.environment == ToolEnvironment::WslUbuntu && !profile.wsl_available {
                (
                    false,
                    Some("Requires WSL2 Ubuntu, which is not available on this host.".to_string()),
                )
            } else if tool.id == "procmon64" || tool.id == "frida-portable" {
                if !profile.windows_sandbox_available && !already_ok {
                    (
                        false,
                        Some(
                            "Requires Windows Sandbox to be enabled for safe isolated tracing."
                                .to_string(),
                        ),
                    )
                } else {
                    (true, None)
                }
            } else {
                (true, None)
            };

        let (action, reason, dl_bytes, inst_bytes) = match mode {
            SetupMode::UseExisting => {
                if already_ok {
                    (
                        "reuse",
                        "Existing verified installation will be reused (zero downloads).",
                        0,
                        0,
                    )
                } else {
                    (
                        "skip",
                        "Use Existing mode performs no downloads or installations.",
                        0,
                        0,
                    )
                }
            }
            SetupMode::Recommended => {
                if already_ok {
                    (
                        "reuse",
                        "Operational installation already detected; reused automatically.",
                        0,
                        0,
                    )
                } else if tool.essential && compatible {
                    selected_install_count += 1;
                    let dl = (tool.estimated_storage_bytes as f64 * 0.65) as u64;
                    total_download_bytes += dl;
                    total_install_bytes += tool.estimated_storage_bytes;
                    (
                        "install_missing_essential",
                        "Essential dependency missing; queued for trusted installation.",
                        dl,
                        tool.estimated_storage_bytes,
                    )
                } else if tool.optional {
                    (
                        "exclude_optional",
                        "Optional component excluded by default in Recommended Setup.",
                        0,
                        0,
                    )
                } else {
                    (
                        "blocked_incompatible",
                        "Essential dependency blocked by missing prerequisite environment.",
                        0,
                        0,
                    )
                }
            }
            SetupMode::Custom => {
                if already_ok {
                    ("reuse", "Existing verified installation preserved (never reinstalled automatically).", 0, 0)
                } else if custom_set.contains(tool.id.as_str()) {
                    if !compatible {
                        warnings.push(format!(
                            "Blocked incompatible selection '{}': {}",
                            tool.display_name,
                            incompat_reason
                                .as_deref()
                                .unwrap_or("environment incompatible")
                        ));
                        (
                            "blocked_incompatible",
                            "Selection blocked due to environment incompatibility.",
                            0,
                            0,
                        )
                    } else {
                        // Flag unmet dependencies
                        for dep in &tool.dependencies {
                            if let Some(dep_tool) = by_id.get(dep.as_str()) {
                                let dep_ok = dep_tool.installed == InstallState::Installed
                                    && dep_tool.working == HealthState::Working;
                                if !dep_ok && !custom_set.contains(dep.as_str()) {
                                    warnings.push(format!(
                                        "'{}' depends on '{}', which is not currently installed or selected.",
                                        tool.display_name, dep_tool.display_name
                                    ));
                                }
                            }
                        }
                        selected_install_count += 1;
                        let dl = (tool.estimated_storage_bytes as f64 * 0.65) as u64;
                        total_download_bytes += dl;
                        total_install_bytes += tool.estimated_storage_bytes;
                        (
                            "install_selected",
                            "Selected by user in Custom Setup.",
                            dl,
                            tool.estimated_storage_bytes,
                        )
                    }
                } else {
                    ("skip", "Not selected.", 0, 0)
                }
            }
        };

        items.push(SetupPlanItem {
            tool_id: tool.id.clone(),
            display_name: tool.display_name.clone(),
            action: action.to_string(),
            reason: reason.to_string(),
            download_bytes: dl_bytes,
            install_bytes: inst_bytes,
            compatible,
            incompatibility_reason: incompat_reason,
            dependencies: tool.dependencies.clone(),
        });
    }

    let unavailable_features: Vec<String> = capabilities
        .iter()
        .filter(|c| {
            matches!(
                c.status,
                CapabilityStatus::Unavailable | CapabilityStatus::Degraded
            )
        })
        .map(|c| format!("{} (missing: {})", c.name, c.missing_tool_ids.join(", ")))
        .collect();

    SetupPlan {
        mode,
        reusable_count,
        missing_essential_count,
        selected_install_count,
        total_download_bytes,
        total_install_bytes,
        items,
        unavailable_features,
        warnings,
        live_installation_phase_note:
            "Verified installations are reused automatically and never overwritten. Missing dependencies can be previewed with live official SHA-256 / GPG metadata and installed with explicit approval in Tool Manager -> Dependency Manager."
                .to_string(),
    }
}

pub fn build_verification_summary(
    tools: &[ToolComponent],
    capabilities: &[CapabilityMapping],
) -> VerificationSummary {
    let mut verified_components = Vec::new();
    let mut needs_configuration = Vec::new();
    let mut needs_repair = Vec::new();
    let mut missing_dependencies = Vec::new();
    let mut verification_failures = Vec::new();

    for t in tools {
        if t.installed == InstallState::Installed && t.working == HealthState::Working {
            verified_components.push(t.display_name.clone());
            if t.integrated == IntegrationState::NeedsConfiguration {
                needs_configuration.push(t.display_name.clone());
            }
        } else if t.installed == InstallState::Installed
            && matches!(t.working, HealthState::Degraded | HealthState::Broken)
        {
            needs_repair.push(t.display_name.clone());
            if let Some(fail) = &t.failure_info {
                verification_failures.push(format!("{}: {}", t.display_name, fail));
            }
        } else if t.installed == InstallState::Missing {
            if t.essential {
                missing_dependencies.push(format!("{} (essential)", t.display_name));
            } else {
                missing_dependencies.push(format!("{} (optional)", t.display_name));
            }
        }
    }

    let unavailable_capabilities: Vec<String> = capabilities
        .iter()
        .filter(|c| c.status == CapabilityStatus::Unavailable)
        .map(|c| c.name.clone())
        .collect();

    // Missing optional tools MUST NEVER prevent entering the main workspace (Section 06 Step 5).
    let can_enter_workspace = true;
    let summary_message = format!(
        "{} components verified operational. {} optional/missing components detected; workspace entry is permitted.",
        verified_components.len(),
        missing_dependencies.len()
    );

    VerificationSummary {
        verified_components,
        needs_configuration,
        needs_repair,
        missing_dependencies,
        unavailable_capabilities,
        verification_failures,
        can_enter_workspace,
        summary_message,
    }
}

pub fn build_tool_diagnostic_report(
    tool: &ToolComponent,
    capabilities: &[CapabilityMapping],
) -> ToolDiagnosticReport {
    let dependent_capabilities: Vec<CapabilityMapping> = capabilities
        .iter()
        .filter(|c| c.required_tool_ids.iter().any(|id| id == &tool.id))
        .cloned()
        .collect();

    let mut recommended_actions = Vec::new();
    match (&tool.installed, &tool.working, &tool.integrated) {
        (InstallState::Missing, _, _) => {
            recommended_actions.push(
                "Use 'Locate Installation' if this tool is installed in a non-standard directory."
                    .to_string(),
            );
            recommended_actions.push(
                "Or open Tool Manager -> Dependency Manager to preview official source metadata and install with explicit approval."
                    .to_string(),
            );
        }
        (InstallState::Installed, HealthState::Degraded | HealthState::Broken, _) => {
            recommended_actions
                .push("Verify the installation path and prerequisite runtimes.".to_string());
            recommended_actions
                .push("Run 'Verify' again after resolving the reported failure.".to_string());
        }
        (InstallState::Installed, HealthState::Working, IntegrationState::NeedsConfiguration) => {
            recommended_actions
                .push("Review tool path or environment settings in Configure.".to_string());
        }
        (InstallState::Installed, HealthState::Working, IntegrationState::NotIntegrated) => {
            recommended_actions.push(format!("Tool is healthy. {}", tool.integration_note));
        }
        _ => {
            recommended_actions
                .push("Component is operational and integrated. No action required.".to_string());
        }
    }

    ToolDiagnosticReport {
        diagnostic_id: format!("AB-TOOL-{}", Uuid::new_v4().to_string()[..8].to_uppercase()),
        generated_at: Utc::now(),
        tool: tool.clone(),
        dependent_capabilities,
        recommended_actions,
    }
}

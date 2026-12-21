use crate::commands::AppState;
use crate::diagnostics::AppErrorPayload;
use crate::discovery::registry::build_verification_summary;
use crate::discovery::types::{
    CachedDiscoveryBundle, OnboardingState, SetupMode, SetupPlan, SystemProfile,
    ToolDiagnosticReport,
};
use crate::discovery::{
    execute_full_discovery, execute_system_detection, generate_diagnostic_report, plan_setup,
};
use crate::logging::LogLevel;
use crate::security::validate_and_inspect_path;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, State};

const PROGRESS_EVENT: &str = "discovery://progress";

#[tauri::command]
pub fn get_onboarding_state(
    state: State<'_, AppState>,
) -> Result<OnboardingState, AppErrorPayload> {
    state.db.load_onboarding_state()
}

#[tauri::command]
pub fn complete_onboarding(
    setup_mode: SetupMode,
    selected_component_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<OnboardingState, AppErrorPayload> {
    let saved =
        state
            .db
            .save_onboarding_state(true, Some(setup_mode.clone()), &selected_component_ids)?;
    state.logs.push(
        LogLevel::Info,
        "onboarding",
        format!(
            "First-launch onboarding completed (mode: {:?}, selected components: {}).",
            setup_mode,
            selected_component_ids.len()
        ),
        None,
    );
    Ok(saved)
}

#[tauri::command]
pub fn reset_onboarding(state: State<'_, AppState>) -> Result<OnboardingState, AppErrorPayload> {
    let updated = state.db.save_onboarding_state(false, None, &[])?;
    state.logs.push(
        LogLevel::Info,
        "onboarding",
        "Onboarding wizard re-enabled by user; existing tool overrides preserved.",
        None,
    );
    Ok(updated)
}

#[tauri::command]
pub fn get_cached_discovery(
    state: State<'_, AppState>,
) -> Result<CachedDiscoveryBundle, AppErrorPayload> {
    state.db.load_cached_discovery()
}

#[tauri::command]
pub fn cancel_discovery(state: State<'_, AppState>) {
    state.discovery_cancel.store(true, Ordering::Relaxed);
    state.logs.push(
        LogLevel::Warn,
        "discovery",
        "Cancellation requested for active environment/tool discovery.",
        None,
    );
}

#[tauri::command]
pub async fn run_system_detection(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SystemProfile, AppErrorPayload> {
    state.discovery_cancel.store(false, Ordering::Relaxed);
    let settings = state.db.load_settings()?;
    let wsl_distro = settings.engine.wsl_distro.clone();
    let ollama_endpoint = settings.ai.local_endpoint.clone();
    let extra_dirs = settings.tools.discovery_paths.clone();
    let cancel = state.discovery_cancel.clone();
    let app_clone = app.clone();

    let (profile, _wsl, _wv2) = tokio::task::spawn_blocking(move || {
        execute_system_detection(&wsl_distro, &ollama_endpoint, &extra_dirs, &cancel, |ev| {
            let _ = app_clone.emit(PROGRESS_EVENT, &ev);
        })
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "DISCOVERY_TASK_JOIN_FAILED",
            "System detection background task failed unexpectedly.",
            err.to_string(),
            "Retry system detection.",
            true,
        )
    })??;

    state.db.save_system_profile(&profile)?;
    state.logs.push(
        LogLevel::Info,
        "discovery",
        format!(
            "System detection completed: {} ({} cores/{} threads), WSL={}, Ollama models={}.",
            profile.os_name,
            profile.cpu_physical_cores,
            profile.cpu_logical_threads,
            profile.wsl_available,
            profile.ollama_models.len()
        ),
        None,
    );
    Ok(profile)
}

#[tauri::command]
pub async fn run_tool_discovery(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CachedDiscoveryBundle, AppErrorPayload> {
    state.discovery_cancel.store(false, Ordering::Relaxed);
    let settings = state.db.load_settings()?;
    let overrides = state.db.load_tool_overrides()?;
    let verified_integrations = state.db.load_verified_integrations()?;
    let wsl_distro = settings.engine.wsl_distro.clone();
    let ollama_endpoint = settings.ai.local_endpoint.clone();
    let extra_dirs = settings.tools.discovery_paths.clone();
    let cancel = state.discovery_cancel.clone();
    let app_clone = app.clone();

    let output = tokio::task::spawn_blocking(move || {
        execute_full_discovery(
            &wsl_distro,
            &ollama_endpoint,
            &extra_dirs,
            &overrides,
            &verified_integrations,
            &cancel,
            |ev| {
                let _ = app_clone.emit(PROGRESS_EVENT, &ev);
            },
        )
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "DISCOVERY_TASK_JOIN_FAILED",
            "Tool discovery background task failed unexpectedly.",
            err.to_string(),
            "Retry tool discovery from Tool Manager.",
            true,
        )
    })??;

    state.db.save_system_profile(&output.system_profile)?;
    state
        .db
        .save_cached_tools(&output.tools, &output.capabilities)?;

    state.logs.push(
        LogLevel::Info,
        "tools",
        format!(
            "Tool discovery cached {} components ({} verified working, {} capabilities mapped).",
            output.tools.len(),
            output.verification.verified_components.len(),
            output.capabilities.len()
        ),
        None,
    );

    Ok(CachedDiscoveryBundle {
        captured_at: Some(output.system_profile.captured_at),
        system_profile: Some(output.system_profile),
        tools: output.tools,
        capabilities: output.capabilities,
        verification: Some(output.verification),
    })
}

#[tauri::command]
pub async fn verify_tool(
    tool_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CachedDiscoveryBundle, AppErrorPayload> {
    state.logs.push(
        LogLevel::Info,
        "tools",
        format!("Running targeted verification for component '{tool_id}'."),
        None,
    );
    // Re-runs fast consolidated probe (~0.5-1s) so dependencies and capabilities stay consistent.
    run_tool_discovery(app, state).await
}

#[tauri::command]
pub async fn locate_tool_installation(
    tool_id: String,
    custom_path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CachedDiscoveryBundle, AppErrorPayload> {
    let trimmed = custom_path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err(AppErrorPayload::new(
            "TOOL_PATH_EMPTY",
            "Please provide an installation path for this component.",
            "Empty path passed to locate_tool_installation.",
            "Browse for an executable/directory or enter an absolute Windows or WSL path.",
            false,
        ));
    }

    // Allow either validated Windows host paths or clean POSIX WSL paths (/opt/..., /home/..., /usr/...)
    if trimmed.starts_with('/') {
        if trimmed.contains("..")
            || trimmed.contains('\0')
            || trimmed.chars().any(|c| c.is_control())
        {
            return Err(AppErrorPayload::new(
                "TOOL_WSL_PATH_INVALID",
                "WSL tool path must not contain traversal ('..') or control characters.",
                format!("Rejected WSL path: {trimmed}"),
                "Provide a canonical Linux path inside WSL2 (e.g., /home/user/tools/ghidra).",
                false,
            ));
        }
    } else {
        validate_and_inspect_path(trimmed)?;
    }

    state.db.set_tool_override(&tool_id, trimmed)?;
    state.logs.push(
        LogLevel::Info,
        "tools",
        format!("Saved user installation path override for '{tool_id}' -> '{trimmed}'."),
        None,
    );
    run_tool_discovery(app, state).await
}

#[tauri::command]
pub async fn clear_tool_override(
    tool_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CachedDiscoveryBundle, AppErrorPayload> {
    state.db.clear_tool_override(&tool_id)?;
    state.logs.push(
        LogLevel::Info,
        "tools",
        format!("Cleared custom path override for '{tool_id}'; restoring auto-discovery."),
        None,
    );
    run_tool_discovery(app, state).await
}

#[tauri::command]
pub async fn repair_tool_integration(
    tool_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<CachedDiscoveryBundle, AppErrorPayload> {
    // Non-destructive repair: clears stale broken custom overrides if path no longer exists and re-verifies.
    let overrides = state.db.load_tool_overrides()?;
    if let Some(path) = overrides.get(&tool_id) {
        if !path.starts_with('/') && !std::path::Path::new(path).exists() {
            state.db.clear_tool_override(&tool_id)?;
            state.logs.push(
                LogLevel::Warn,
                "tools",
                format!("Removed stale custom override for '{tool_id}' during integration repair."),
                None,
            );
        }
    }
    state.logs.push(
        LogLevel::Info,
        "tools",
        format!(
            "Ran non-destructive integration check for '{tool_id}' (existing external engines remain unmodified)."
        ),
        None,
    );
    let bundle = run_tool_discovery(app, state).await?;
    Ok(CachedDiscoveryBundle {
        verification: if bundle.tools.is_empty() {
            None
        } else {
            Some(build_verification_summary(
                &bundle.tools,
                &bundle.capabilities,
            ))
        },
        ..bundle
    })
}

#[tauri::command]
pub fn get_tool_diagnostic_report(
    tool_id: String,
    state: State<'_, AppState>,
) -> Result<ToolDiagnosticReport, AppErrorPayload> {
    let bundle = state.db.load_cached_discovery()?;
    generate_diagnostic_report(&tool_id, &bundle)
}

#[tauri::command]
pub fn compute_setup_plan(
    mode: SetupMode,
    custom_selected_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<SetupPlan, AppErrorPayload> {
    let bundle = state.db.load_cached_discovery()?;
    plan_setup(mode, &custom_selected_ids, &bundle)
}

use crate::commands::discovery::run_tool_discovery;
use crate::commands::AppState;
use crate::dependencies::{
    build_dependency_plan, build_one_click_fix_result, execute_dependency_run,
    execute_tool_remediation, run_repair_workflow, trusted_package_catalog, BatchFixResult,
    DependencyPlanPreview, DependencyRunRecord, OneClickFixResult, RepairWorkflowResult,
    TrustedPackageSpec,
};
use crate::diagnostics::AppErrorPayload;
use crate::discovery::types::{HealthState, InstallState, IntegrationState, SetupMode};
use crate::logging::LogLevel;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, State};

const DEP_PROGRESS_EVENT: &str = "dependency://progress";

#[tauri::command]
pub fn get_trusted_package_catalog() -> Vec<TrustedPackageSpec> {
    trusted_package_catalog()
}

#[tauri::command]
pub async fn preview_dependency_plan(
    mode: SetupMode,
    selected_tool_ids: Vec<String>,
    probe_live_metadata: Option<bool>,
    state: State<'_, AppState>,
) -> Result<DependencyPlanPreview, AppErrorPayload> {
    let settings = state.db.load_settings()?;
    let bundle = state.db.load_cached_discovery()?;
    let wsl_distro = settings.engine.wsl_distro.clone();
    let local_only = settings.privacy_security.local_only_operation;
    let do_probe = probe_live_metadata.unwrap_or(true);

    tokio::task::spawn_blocking(move || {
        build_dependency_plan(
            mode,
            &selected_tool_ids,
            &bundle,
            &wsl_distro,
            local_only,
            do_probe,
            None,
        )
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "DEP_PLAN_TASK_FAILED",
            "Dependency planning background task failed unexpectedly.",
            err.to_string(),
            "Retry previewing the dependency plan.",
            true,
        )
    })?
}

#[tauri::command]
pub async fn execute_dependency_plan(
    mode: SetupMode,
    selected_tool_ids: Vec<String>,
    approved: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<DependencyRunRecord, AppErrorPayload> {
    if !approved {
        return Err(AppErrorPayload::new(
            "DEP_APPROVAL_REQUIRED",
            "Explicit user approval is required before executing dependency installations.",
            "execute_dependency_plan invoked with approved=false.",
            "Review the proposed changes, official sources, and storage estimates, then approve execution.",
            false,
        ));
    }

    state.dep_cancel.store(false, Ordering::Relaxed);
    let settings = state.db.load_settings()?;
    let bundle = state.db.load_cached_discovery()?;
    let wsl_distro = settings.engine.wsl_distro.clone();
    let local_only = settings.privacy_security.local_only_operation;
    let cancel = state.dep_cancel.clone();
    let staging_root = state
        .db
        .db_path()
        .parent()
        .map(|p| p.join("dep_staging"))
        .unwrap_or_else(|| std::env::temp_dir().join("antibits_dep_staging"));
    let app_clone = app.clone();

    let run = tokio::task::spawn_blocking(move || {
        let plan = build_dependency_plan(
            mode,
            &selected_tool_ids,
            &bundle,
            &wsl_distro,
            local_only,
            true,
            None,
        )?;
        execute_dependency_run(&plan, approved, &wsl_distro, &staging_root, &cancel, |ev| {
            let _ = app_clone.emit(DEP_PROGRESS_EVENT, &ev);
        })
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "DEP_EXEC_TASK_FAILED",
            "Dependency execution background task failed unexpectedly.",
            err.to_string(),
            "Inspect diagnostic logs and run Repair Integration if needed.",
            true,
        )
    })??;

    state.db.save_dependency_run(&run)?;
    state.logs.push(
        if run.failed_count > 0 {
            LogLevel::Warn
        } else {
            LogLevel::Info
        },
        "dependencies",
        format!(
            "Dependency run {} finished ({:?}): {}",
            run.run_id, run.status, run.summary_message
        ),
        None,
    );

    // Post-installation verification refresh if any component completed installation
    if run.completed_count > 0 {
        let _ = run_tool_discovery(app, state).await;
    }

    Ok(run)
}

#[tauri::command]
pub fn cancel_dependency_run(state: State<'_, AppState>) {
    state.dep_cancel.store(true, Ordering::Relaxed);
    state.logs.push(
        LogLevel::Warn,
        "dependencies",
        "Cancellation requested for active dependency management operation.",
        None,
    );
}

#[tauri::command]
pub async fn run_tool_repair_workflow(
    tool_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RepairWorkflowResult, AppErrorPayload> {
    // Step 1: Non-destructively clear broken host path override if target no longer exists
    let overrides = state.db.load_tool_overrides()?;
    let mut stale_override_cleared = false;
    if let Some(path) = overrides.get(&tool_id) {
        if !path.starts_with('/') && !std::path::Path::new(path).exists() {
            state.db.clear_tool_override(&tool_id)?;
            stale_override_cleared = true;
            state.logs.push(
                LogLevel::Warn,
                "dependencies",
                format!("Repair workflow cleared stale custom override for '{tool_id}' ({path})."),
                None,
            );
        }
    }

    // Step 2: Refresh discovery state so verification reflects real post-repair host state
    let bundle = run_tool_discovery(app, state.clone()).await?;
    let settings = state.db.load_settings()?;
    let wsl_distro = settings.engine.wsl_distro.clone();
    let ollama_endpoint = settings.ai.local_endpoint.clone();

    let tool = bundle
        .tools
        .iter()
        .find(|t| t.id == tool_id)
        .cloned()
        .ok_or_else(|| {
            AppErrorPayload::new(
                "DEP_TOOL_NOT_FOUND",
                format!("Component '{tool_id}' was not found in the Tool Registry."),
                format!("Missing tool_id in cached registry: {tool_id}"),
                "Run Rescan Environment and select a registered tool.",
                false,
            )
        })?;
    let all_tools = bundle.tools.clone();

    let (result, run_record) = tokio::task::spawn_blocking(move || {
        run_repair_workflow(
            &tool,
            &all_tools,
            stale_override_cleared,
            &wsl_distro,
            &ollama_endpoint,
        )
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "DEP_REPAIR_TASK_FAILED",
            "Tool repair background workflow failed unexpectedly.",
            err.to_string(),
            "Retry Repair Integration from Tool Manager.",
            true,
        )
    })?;

    state.db.save_dependency_run(&run_record)?;
    state.logs.push(
        LogLevel::Info,
        "dependencies",
        format!(
            "Repair workflow {} completed for '{}': {}",
            result.run_id, result.tool_id, result.summary_message
        ),
        None,
    );

    Ok(result)
}

#[tauri::command]
pub fn list_dependency_runs(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<DependencyRunRecord>, AppErrorPayload> {
    state.db.list_dependency_runs(limit.unwrap_or(25))
}

#[tauri::command]
pub fn get_dependency_run(
    run_id: String,
    state: State<'_, AppState>,
) -> Result<Option<DependencyRunRecord>, AppErrorPayload> {
    state.db.get_dependency_run(&run_id)
}

#[tauri::command]
pub async fn fix_tool_one_click(
    tool_id: String,
    allow_install_or_elevation: Option<bool>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<OneClickFixResult, AppErrorPayload> {
    let allow = allow_install_or_elevation.unwrap_or(false);
    let mut bundle = state.db.load_cached_discovery()?;
    if bundle.tools.is_empty() {
        bundle = run_tool_discovery(app.clone(), state.clone()).await?;
    }

    let before = bundle
        .tools
        .iter()
        .find(|t| t.id == tool_id)
        .cloned()
        .ok_or_else(|| {
            AppErrorPayload::new(
                "FIX_TOOL_NOT_FOUND",
                format!("Component '{tool_id}' was not found in the Tool Registry."),
                format!("Missing tool_id in discovery cache: {tool_id}"),
                "Run Rescan Environment and select a registered tool.",
                false,
            )
        })?;

    let settings = state.db.load_settings()?;
    let before_for_task = before.clone();
    let settings_for_task = settings.clone();

    let outcome = tokio::task::spawn_blocking(move || {
        execute_tool_remediation(&before_for_task, &settings_for_task, allow)
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "FIX_TASK_FAILED",
            "One-click remediation background task failed unexpectedly.",
            err.to_string(),
            "Retry fixing the tool from Tool Manager.",
            true,
        )
    })?;

    if outcome.clear_override {
        let _ = state.db.clear_tool_override(&tool_id);
    }
    if let Some(ref path) = outcome.set_override_path {
        let _ = state.db.set_tool_override(&tool_id, path);
    }
    if let Some(ref next_settings) = outcome.updated_settings {
        let _ = state.db.save_settings(next_settings);
    }
    if let Some(ref note) = outcome.mark_integrated_note {
        let _ = state.db.set_verified_integration(&tool_id, note);
    }

    // If user permission is required for download/install/elevation, return immediately without
    // running an unnecessary full environment rescan.
    if outcome.requires_permission {
        let result = build_one_click_fix_result(&before, &before, outcome);
        state.logs.push(
            LogLevel::Info,
            "dependencies",
            format!(
                "One-click setup for '{}' paused awaiting explicit user permission.",
                before.display_name
            ),
            None,
        );
        return Ok(result);
    }

    if matches!(
        tool_id.as_str(),
        "wsl2-ubuntu" | "rea-controller" | "rea-autopilot-engine"
    ) {
        let _ = crate::commands::engine::check_engine_health(state.clone()).await;
    }

    let refreshed = run_tool_discovery(app, state.clone()).await?;
    let after = refreshed
        .tools
        .iter()
        .find(|t| t.id == tool_id)
        .cloned()
        .unwrap_or_else(|| before.clone());

    let result = build_one_click_fix_result(&before, &after, outcome);

    let _ = state.db.append_audit_chain_event(
        "tools",
        "one_click_fix",
        &serde_json::json!({
            "fixId": result.fix_id,
            "toolId": result.tool_id,
            "fixed": result.fixed,
            "allowInstallOrElevation": allow,
            "previousWorking": result.previous_working,
            "newWorking": result.new_working,
            "previousIntegrated": result.previous_integrated,
            "newIntegrated": result.new_integrated,
            "actionsCount": result.actions_taken.len(),
        }),
    );

    state.logs.push(
        if result.fixed {
            LogLevel::Info
        } else {
            LogLevel::Warn
        },
        "dependencies",
        format!(
            "One-click fix {} for '{}': {}",
            result.fix_id, result.tool_id, result.summary_message
        ),
        None,
    );

    Ok(result)
}

#[tauri::command]
pub async fn fix_all_tool_issues(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<BatchFixResult, AppErrorPayload> {
    let mut bundle = state.db.load_cached_discovery()?;
    if bundle.tools.is_empty() {
        bundle = run_tool_discovery(app.clone(), state.clone()).await?;
    }

    // Collect every installed degraded/unintegrated tool plus any unscanned WSL tools.
    // Never auto-downloads missing tools silently without explicit per-tool permission.
    let mut targets: Vec<_> = bundle
        .tools
        .iter()
        .filter(|t| {
            t.installed == InstallState::Unscanned
                || (t.installed == InstallState::Installed
                    && (t.working != HealthState::Working
                        || t.integrated != IntegrationState::Integrated))
        })
        .cloned()
        .collect();

    // Sort priority so foundational infrastructure wakes/connects first.
    targets.sort_by_key(|t| match t.id.as_str() {
        "wsl2-ubuntu" => 0,
        "rea-controller" => 1,
        "rea-autopilot-engine" => 2,
        "ollama-runtime" => 3,
        _ => 10,
    });

    if targets.is_empty() {
        let missing_count = bundle
            .tools
            .iter()
            .filter(|t| t.installed == InstallState::Missing)
            .count();
        return Ok(BatchFixResult {
            attempted_count: 0,
            fixed_count: 0,
            permission_needed_count: missing_count,
            results: Vec::new(),
            summary_message: if missing_count > 0 {
                format!(
                    "All installed tools are Working and Integrated ({missing_count} uninstalled component(s) available for permission-gated Setup)."
                )
            } else {
                "All registered tools are already Working and Integrated.".into()
            },
        });
    }

    let mut outcomes = Vec::with_capacity(targets.len());
    let mut touched_engine = false;

    for tool in &targets {
        let settings = state.db.load_settings()?;
        let tool_for_task = tool.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            execute_tool_remediation(&tool_for_task, &settings, false)
        })
        .await
        .map_err(|err| {
            AppErrorPayload::new(
                "BATCH_FIX_TASK_FAILED",
                "Batch tool remediation background task failed unexpectedly.",
                err.to_string(),
                "Retry fixing individual tools from Tool Manager.",
                true,
            )
        })?;

        if outcome.clear_override {
            let _ = state.db.clear_tool_override(&tool.id);
        }
        if let Some(ref path) = outcome.set_override_path {
            let _ = state.db.set_tool_override(&tool.id, path);
        }
        if let Some(ref next_settings) = outcome.updated_settings {
            let _ = state.db.save_settings(next_settings);
        }
        if let Some(ref note) = outcome.mark_integrated_note {
            let _ = state.db.set_verified_integration(&tool.id, note);
        }
        if matches!(
            tool.id.as_str(),
            "wsl2-ubuntu" | "rea-controller" | "rea-autopilot-engine"
        ) {
            touched_engine = true;
        }
        outcomes.push((tool.clone(), outcome));
    }

    if touched_engine {
        let _ = crate::commands::engine::check_engine_health(state.clone()).await;
    }

    let refreshed = run_tool_discovery(app, state.clone()).await?;
    let mut results = Vec::with_capacity(outcomes.len());
    let mut fixed_count = 0usize;
    let mut permission_needed_count = 0usize;

    for (before, outcome) in outcomes {
        let after = refreshed
            .tools
            .iter()
            .find(|t| t.id == before.id)
            .cloned()
            .unwrap_or_else(|| before.clone());
        let item = build_one_click_fix_result(&before, &after, outcome);
        if item.fixed {
            fixed_count += 1;
        }
        if item.requires_permission {
            permission_needed_count += 1;
        }
        results.push(item);
    }

    let attempted_count = results.len();
    let summary_message = format!(
        "Fixed {fixed_count} of {attempted_count} tool issue(s) in one pass (verified live post-fix)."
    );

    let _ = state.db.append_audit_chain_event(
        "tools",
        "batch_one_click_fix",
        &serde_json::json!({
            "attemptedCount": attempted_count,
            "fixedCount": fixed_count,
            "permissionNeededCount": permission_needed_count,
        }),
    );

    state.logs.push(
        if fixed_count > 0 {
            LogLevel::Info
        } else {
            LogLevel::Warn
        },
        "dependencies",
        summary_message.clone(),
        None,
    );

    Ok(BatchFixResult {
        attempted_count,
        fixed_count,
        permission_needed_count,
        results,
        summary_message,
    })
}

use crate::cleanroom::{
    build_and_verify_cleanroom, capture_installed_apps_snapshot, diff_registry_snapshots,
    diff_trace_summaries, launch_approved_sandbox_wsb, parse_trace_artifact,
    prepare_isolated_sandbox_session, scaffold_cleanroom_workspace, synthesize_cleanroom_spec,
    CleanRoomBuildResult, CleanRoomWorkspaceRecord, DifferentialTraceReport, RegistryFootprintDiff,
    RegistryFootprintSnapshot, RegistryFootprintSummary, SandboxTraceSession,
};
use crate::commands::AppState;
use crate::diagnostics::AppErrorPayload;
use crate::logging::LogLevel;
use chrono::Utc;
use tauri::State;

#[tauri::command]
pub async fn scan_installed_apps_registry(
    label: Option<String>,
    state: State<'_, AppState>,
) -> Result<RegistryFootprintSnapshot, AppErrorPayload> {
    let snap = tokio::task::spawn_blocking(move || capture_installed_apps_snapshot(label))
        .await
        .map_err(|e| {
            AppErrorPayload::new(
                "REG_SCAN_JOIN",
                "Installed application registry scan task failed.",
                e.to_string(),
                "Retry scanning installed applications.",
                true,
            )
        })?;

    state.db.save_registry_snapshot(&snap)?;
    let _ = state.db.append_audit_chain_event(
        "cleanroom",
        "registry_snapshot",
        &serde_json::json!({
            "snapshotId": snap.snapshot_id,
            "totalApps": snap.total_apps,
            "totalAppPaths": snap.total_app_paths,
            "sha256": snap.sha256,
        }),
    );
    state.logs.push(
        LogLevel::Info,
        "cleanroom",
        format!(
            "Captured read-only registry footprint {} ({} apps, {} App Paths).",
            snap.snapshot_id, snap.total_apps, snap.total_app_paths
        ),
        None,
    );
    Ok(snap)
}

#[tauri::command]
pub fn list_registry_snapshots(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<RegistryFootprintSummary>, AppErrorPayload> {
    state.db.list_registry_snapshots(limit.unwrap_or(20))
}

#[tauri::command]
pub fn diff_registry_footprint_snapshots(
    baseline_id: String,
    current_id: String,
    state: State<'_, AppState>,
) -> Result<RegistryFootprintDiff, AppErrorPayload> {
    let base = state
        .db
        .get_registry_snapshot(&baseline_id)?
        .ok_or_else(|| {
            AppErrorPayload::new(
                "REG_SNAP_NOT_FOUND",
                format!("Baseline snapshot '{baseline_id}' was not found."),
                "Missing snapshot in SQLite.",
                "Select two valid captured snapshots.",
                false,
            )
        })?;
    let curr = state
        .db
        .get_registry_snapshot(&current_id)?
        .ok_or_else(|| {
            AppErrorPayload::new(
                "REG_SNAP_NOT_FOUND",
                format!("Comparison snapshot '{current_id}' was not found."),
                "Missing snapshot in SQLite.",
                "Select two valid captured snapshots.",
                false,
            )
        })?;
    Ok(diff_registry_snapshots(&base, &curr))
}

#[tauri::command]
pub async fn prepare_sandbox_trace_session(
    target_path: String,
    state: State<'_, AppState>,
) -> Result<SandboxTraceSession, AppErrorPayload> {
    let settings = state.db.load_settings()?;
    let data_dir = state.data_dir.clone();
    let discovery_paths = settings.tools.discovery_paths.clone();

    let session = tokio::task::spawn_blocking(move || {
        prepare_isolated_sandbox_session(&data_dir, &target_path, &discovery_paths)
    })
    .await
    .map_err(|e| {
        AppErrorPayload::new(
            "TRACE_PREP_JOIN",
            "Sandbox trace session preparation failed.",
            e.to_string(),
            "Retry preparing the isolated trace session.",
            true,
        )
    })??;

    state.db.save_sandbox_trace_session(&session)?;
    let _ = state.db.append_audit_chain_event(
        "cleanroom",
        "sandbox_trace_prepared",
        &serde_json::json!({
            "sessionId": session.session_id,
            "targetFileName": session.target_file_name,
            "networkDisabled": session.network_disabled,
            "inputReadOnly": session.input_read_only,
        }),
    );
    state.logs.push(
        LogLevel::Info,
        "cleanroom",
        format!(
            "Prepared isolated Windows Sandbox trace session {} (Networking=Disable, Input=ReadOnly) for '{}'.",
            session.session_id, session.target_file_name
        ),
        None,
    );
    Ok(session)
}

#[tauri::command]
pub fn launch_sandbox_trace_session(
    session_id: String,
    approved: bool,
    state: State<'_, AppState>,
) -> Result<SandboxTraceSession, AppErrorPayload> {
    let mut session = state
        .db
        .get_sandbox_trace_session(&session_id)?
        .ok_or_else(|| {
            AppErrorPayload::new(
                "TRACE_SESSION_NOT_FOUND",
                format!("Sandbox trace session '{session_id}' not found."),
                "Missing session ID in SQLite.",
                "Prepare a new trace session first.",
                false,
            )
        })?;

    launch_approved_sandbox_wsb(&session.wsb_path, approved)?;
    session.status = "launched".to_string();
    session.updated_at = Utc::now();
    state.db.save_sandbox_trace_session(&session)?;

    let _ = state.db.append_audit_chain_event(
        "cleanroom",
        "sandbox_trace_launched",
        &serde_json::json!({
            "sessionId": session.session_id,
            "wsbPath": session.wsb_path,
        }),
    );
    state.logs.push(
        LogLevel::Info,
        "cleanroom",
        format!(
            "Launched isolated Windows Sandbox VM for session {} (explicitly approved).",
            session.session_id
        ),
        None,
    );
    Ok(session)
}

#[tauri::command]
pub async fn parse_sandbox_trace_output(
    session_id: String,
    trace_file_path: String,
    process_filter: Option<String>,
    state: State<'_, AppState>,
) -> Result<SandboxTraceSession, AppErrorPayload> {
    let mut session = state
        .db
        .get_sandbox_trace_session(&session_id)?
        .ok_or_else(|| {
            AppErrorPayload::new(
                "TRACE_SESSION_NOT_FOUND",
                format!("Sandbox trace session '{session_id}' not found."),
                "Missing session ID in SQLite.",
                "Select a valid trace session.",
                false,
            )
        })?;

    let sid = session_id.clone();
    let summary = tokio::task::spawn_blocking(move || {
        parse_trace_artifact(&sid, &trace_file_path, process_filter.as_deref())
    })
    .await
    .map_err(|e| {
        AppErrorPayload::new(
            "TRACE_PARSE_JOIN",
            "Trace parsing task failed.",
            e.to_string(),
            "Retry parsing the CSV/JSON trace file.",
            true,
        )
    })??;

    session.status = "parsed".to_string();
    session.summary = Some(summary.clone());
    session.updated_at = Utc::now();
    state.db.save_sandbox_trace_session(&session)?;

    state.logs.push(
        LogLevel::Info,
        "cleanroom",
        format!(
            "Parsed trace {} for session {}: {} events, {} files read, {} DLLs, {} reg keys.",
            summary.parsed_from_path,
            session.session_id,
            summary.total_events,
            summary.files_read.len(),
            summary.dlls_loaded.len(),
            summary.registry_keys_read.len() + summary.registry_keys_written.len()
        ),
        None,
    );
    Ok(session)
}

#[tauri::command]
pub fn list_sandbox_trace_sessions(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<SandboxTraceSession>, AppErrorPayload> {
    state.db.list_sandbox_trace_sessions(limit.unwrap_or(20))
}

#[tauri::command]
pub fn diff_sandbox_trace_sessions(
    baseline_session_id: String,
    comparison_session_id: String,
    state: State<'_, AppState>,
) -> Result<DifferentialTraceReport, AppErrorPayload> {
    let base = state
        .db
        .get_sandbox_trace_session(&baseline_session_id)?
        .and_then(|s| s.summary)
        .ok_or_else(|| {
            AppErrorPayload::new(
                "TRACE_SUMMARY_MISSING",
                format!("Session '{baseline_session_id}' has no parsed trace output yet."),
                "Baseline session summary is None.",
                "Parse a Procmon CSV or JSON trace for the baseline session first.",
                false,
            )
        })?;
    let comp = state
        .db
        .get_sandbox_trace_session(&comparison_session_id)?
        .and_then(|s| s.summary)
        .ok_or_else(|| {
            AppErrorPayload::new(
                "TRACE_SUMMARY_MISSING",
                format!("Session '{comparison_session_id}' has no parsed trace output yet."),
                "Comparison session summary is None.",
                "Parse a Procmon CSV or JSON trace for the comparison session first.",
                false,
            )
        })?;
    Ok(diff_trace_summaries(&base, &comp))
}

#[tauri::command]
pub async fn generate_cleanroom_spec_and_scaffold(
    project_name: String,
    target_path: String,
    language: String,
    trace_session_id: Option<String>,
    custom_output_dir: Option<String>,
    state: State<'_, AppState>,
) -> Result<CleanRoomWorkspaceRecord, AppErrorPayload> {
    let trace_summary = match trace_session_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(sid) => state
            .db
            .get_sandbox_trace_session(sid)?
            .and_then(|s| s.summary),
        None => None,
    };

    let data_dir = state.data_dir.clone();
    let ws = tokio::task::spawn_blocking(move || {
        let spec = synthesize_cleanroom_spec(&target_path, trace_summary.as_ref())?;
        scaffold_cleanroom_workspace(
            &data_dir,
            &project_name,
            &language,
            custom_output_dir.as_deref(),
            spec,
        )
    })
    .await
    .map_err(|e| {
        AppErrorPayload::new(
            "CLN_SCAFFOLD_JOIN",
            "Clean-room specification and scaffolding task failed.",
            e.to_string(),
            "Verify target path and retry.",
            true,
        )
    })??;

    state.db.save_cleanroom_workspace(&ws)?;
    let _ = state.db.append_audit_chain_event(
        "cleanroom",
        "workspace_scaffolded",
        &serde_json::json!({
            "workspaceId": ws.workspace_id,
            "language": ws.language,
            "originalSha256": ws.original_sha256,
            "workspaceDir": ws.workspace_dir,
            "generatedFiles": ws.generated_files.len(),
        }),
    );
    state.logs.push(
        LogLevel::Info,
        "cleanroom",
        format!(
            "Generated Two-Wall Clean-Room Spec & {} scaffold '{}' at {} (original files untouched).",
            ws.language, ws.workspace_id, ws.workspace_dir
        ),
        None,
    );
    Ok(ws)
}

#[tauri::command]
pub async fn build_and_verify_cleanroom_workspace(
    workspace_id: String,
    approved: bool,
    state: State<'_, AppState>,
) -> Result<CleanRoomBuildResult, AppErrorPayload> {
    let mut ws = state
        .db
        .get_cleanroom_workspace(&workspace_id)?
        .ok_or_else(|| {
            AppErrorPayload::new(
                "CLN_WORKSPACE_NOT_FOUND",
                format!("Clean-room workspace '{workspace_id}' was not found."),
                "Missing workspace ID in SQLite.",
                "Generate a clean-room workspace first.",
                false,
            )
        })?;
    let settings = state.db.load_settings()?;
    let wsl_distro = settings.engine.wsl_distro.clone();
    let ws_clone = ws.clone();

    let build = tokio::task::spawn_blocking(move || {
        build_and_verify_cleanroom(&ws_clone, &wsl_distro, approved)
    })
    .await
    .map_err(|e| {
        AppErrorPayload::new(
            "CLN_BUILD_JOIN",
            "Clean-room build verification task failed.",
            e.to_string(),
            "Inspect compiler output and retry.",
            true,
        )
    })??;

    ws.last_build = Some(build.clone());
    ws.updated_at = Utc::now();
    state.db.save_cleanroom_workspace(&ws)?;

    let _ = state.db.append_audit_chain_event(
        "cleanroom",
        "workspace_build_verified",
        &serde_json::json!({
            "workspaceId": ws.workspace_id,
            "buildId": build.build_id,
            "compiler": build.compiler_used,
            "success": build.success,
            "originalSha256Unchanged": build.original_sha256_verified_unchanged,
        }),
    );
    state.logs.push(
        if build.success {
            LogLevel::Info
        } else {
            LogLevel::Warn
        },
        "cleanroom",
        format!(
            "Clean-room build {} ({}) {} in {} ms (original intact: {}).",
            build.build_id,
            build.compiler_used,
            if build.success { "succeeded" } else { "failed" },
            build.duration_ms,
            build.original_sha256_verified_unchanged
        ),
        None,
    );
    Ok(build)
}

#[tauri::command]
pub fn list_cleanroom_workspaces(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<CleanRoomWorkspaceRecord>, AppErrorPayload> {
    state.db.list_cleanroom_workspaces(limit.unwrap_or(20))
}

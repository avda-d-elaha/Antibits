use crate::commands::AppState;
use crate::diagnostics::AppErrorPayload;
use crate::engine::types::{
    CachedEngineStateBundle, EngineCapabilityDescriptor, EngineConnectionState, EngineHealthReport,
    EngineRunRecord, ExecuteReadOnlyRequest, OperationPlan, OperationPlanRequest, OperationPreset,
    ReaArtifactContent, ReaArtifactListResponse,
};
use crate::engine::wsl_bridge::{
    build_operation_plan as compute_plan, compute_dedup_key, discover_capabilities_from_health,
    execute_readonly_operations, list_existing_rea_artifacts as scan_rea_artifacts,
    probe_engine_health, read_rea_artifact as load_rea_artifact, READ_ONLY_OPERATION_IDS,
};
use crate::logging::LogLevel;
use crate::projects::manifest::{atomic_write_manifest, read_and_migrate_manifest};
use crate::projects::types::{ExecutionHistoryRef, ReportRef};
use chrono::Utc;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

struct ActiveDedupGuard<'a> {
    set: &'a Mutex<HashSet<String>>,
    key: String,
}

impl<'a> ActiveDedupGuard<'a> {
    fn acquire(set: &'a Mutex<HashSet<String>>, key: String) -> Result<Self, AppErrorPayload> {
        let mut guard = set.lock().map_err(|_| {
            AppErrorPayload::new(
                "ENGINE_LOCK_POISONED",
                "Engine submission guard lock error.",
                "Mutex poisoned on active_engine_runs.",
                "Restart Antibits to recover.",
                true,
            )
        })?;
        if guard.contains(&key) {
            return Err(AppErrorPayload::new(
                "ENGINE_DUPLICATE_SUBMISSION",
                "An identical read-only engine operation is already running for this target.",
                format!("Duplicate active run blocked for dedup key: {key}"),
                "Wait for the active operation to complete or cancel it before re-running.",
                false,
            ));
        }
        guard.insert(key.clone());
        Ok(Self { set, key })
    }
}

impl Drop for ActiveDedupGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.set.lock() {
            guard.remove(&self.key);
        }
    }
}

#[tauri::command]
pub fn get_cached_engine_state(
    state: State<'_, AppState>,
) -> Result<CachedEngineStateBundle, AppErrorPayload> {
    let mut bundle = state.db.load_engine_cache()?;
    if bundle.capabilities.is_empty() {
        bundle.capabilities = discover_capabilities_from_health(bundle.health.as_ref());
    }
    Ok(bundle)
}

#[tauri::command]
pub async fn check_engine_health(
    state: State<'_, AppState>,
) -> Result<EngineHealthReport, AppErrorPayload> {
    let settings = state.db.load_settings()?;
    let cached_engine_path = state
        .db
        .load_cached_discovery()
        .ok()
        .and_then(|b| b.system_profile)
        .and_then(|p| p.rea_installation.engine_path);
    let cancel = state.engine_cancel.clone();
    cancel.store(false, Ordering::Relaxed);

    let report = tokio::task::spawn_blocking(move || {
        probe_engine_health(&settings, cached_engine_path.as_deref(), &cancel)
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "ENGINE_TASK_JOIN_FAILED",
            "Engine health check task terminated unexpectedly.",
            err.to_string(),
            "Retry checking engine health.",
            true,
        )
    })??;

    let capabilities = discover_capabilities_from_health(Some(&report));
    state.engine.set_status(report.status.clone());
    let _ = state.db.save_engine_cache(&report, &capabilities);

    let level = match report.status.state {
        EngineConnectionState::ConnectedReadOnly | EngineConnectionState::ConnectedControlled => {
            LogLevel::Info
        }
        _ => LogLevel::Warn,
    };
    state.logs.push(
        level,
        "engine",
        format!(
            "Engine health check completed in {} ms ({:?}): {}",
            report.latency_ms, report.status.state, report.status.summary
        ),
        Some(report.correlation_id.clone()),
    );

    Ok(report)
}

#[tauri::command]
pub fn discover_engine_capabilities(
    state: State<'_, AppState>,
) -> Result<Vec<EngineCapabilityDescriptor>, AppErrorPayload> {
    let cached = state.db.load_engine_cache()?;
    let caps = discover_capabilities_from_health(cached.health.as_ref());
    if let Some(health) = cached.health {
        let _ = state.db.save_engine_cache(&health, &caps);
    }
    Ok(caps)
}

#[tauri::command]
pub fn list_operation_presets(
    state: State<'_, AppState>,
) -> Result<Vec<OperationPreset>, AppErrorPayload> {
    state.db.list_operation_presets()
}

#[tauri::command]
pub fn save_operation_preset(
    id: Option<String>,
    name: String,
    description: String,
    operation_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<OperationPreset, AppErrorPayload> {
    for op_id in &operation_ids {
        if !READ_ONLY_OPERATION_IDS.contains(&op_id.as_str()) {
            return Err(AppErrorPayload::new(
                "PRESET_UNSUPPORTED_OP",
                format!("Operation '{op_id}' cannot be stored in a Phase 4 read-only preset."),
                format!("Rejected non-read-only operation '{op_id}' in preset '{name}'."),
                "Select only verified Phase 4 read-only operations.",
                false,
            ));
        }
    }
    let preset =
        state
            .db
            .save_operation_preset(id.as_deref(), &name, &description, &operation_ids)?;
    state.logs.push(
        LogLevel::Info,
        "engine",
        format!(
            "Saved operation preset '{}' ({} operation{}).",
            preset.name,
            preset.operation_ids.len(),
            if preset.operation_ids.len() == 1 {
                ""
            } else {
                "s"
            }
        ),
        None,
    );
    Ok(preset)
}

#[tauri::command]
pub fn delete_operation_preset(
    id: String,
    state: State<'_, AppState>,
) -> Result<(), AppErrorPayload> {
    state.db.delete_operation_preset(&id)?;
    state.logs.push(
        LogLevel::Info,
        "engine",
        format!("Deleted custom operation preset '{id}'."),
        None,
    );
    Ok(())
}

#[tauri::command]
pub fn build_operation_plan(
    request: OperationPlanRequest,
    state: State<'_, AppState>,
) -> Result<OperationPlan, AppErrorPayload> {
    let cached = state.db.load_engine_cache()?;
    let caps = discover_capabilities_from_health(cached.health.as_ref());
    let presets = state.db.list_operation_presets()?;
    let online = cached
        .health
        .as_ref()
        .map(|h| h.status.state == EngineConnectionState::ConnectedReadOnly)
        .unwrap_or(false);

    Ok(compute_plan(&request, &caps, &presets, online))
}

#[tauri::command]
pub async fn execute_readonly_operation(
    request: ExecuteReadOnlyRequest,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<EngineRunRecord, AppErrorPayload> {
    let dedup_key = compute_dedup_key(&request);
    let _dedup_guard = ActiveDedupGuard::acquire(&state.active_engine_runs, dedup_key)?;

    let settings = state.db.load_settings()?;
    let cached = state.db.load_engine_cache()?;
    let health = cached.health.ok_or_else(|| {
        AppErrorPayload::new(
            "ENGINE_NOT_VERIFIED",
            "Run 'Check Engine Health' before executing read-only REA operations.",
            "No verified engine health snapshot cached in SQLite.",
            "Click 'Check Health / Reconnect' in the Execution Plan header.",
            true,
        )
    })?;

    let cancel = state.engine_cancel.clone();
    cancel.store(false, Ordering::Relaxed);

    let req_clone = request.clone();
    let app_clone = app.clone();
    let mut run = tokio::task::spawn_blocking(move || {
        execute_readonly_operations(&req_clone, &settings, &health, &cancel, |ev| {
            let _ = app_clone.emit("engine://run-event", &ev);
        })
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "ENGINE_EXEC_JOIN_FAILED",
            "Read-only engine execution task terminated unexpectedly.",
            err.to_string(),
            "Retry the operation or check diagnostic logs.",
            true,
        )
    })??;

    // Optional non-destructive attachment to active `.antibits` project manifest
    if request.attach_to_project_manifest {
        if let Some(ref manifest_path_str) = request.manifest_path {
            if let Ok(saved_path) = attach_run_to_project_manifest(manifest_path_str, &run) {
                run.saved_report_path = Some(saved_path);
            }
        }
    }

    state.db.save_engine_run(&run)?;
    state.logs.push(
        LogLevel::Info,
        "engine",
        format!(
            "Read-only run {} finished ({:?}): {}",
            run.run_id, run.status, run.summary
        ),
        Some(run.correlation_id.clone()),
    );

    Ok(run)
}

#[tauri::command]
pub fn cancel_engine_operation(state: State<'_, AppState>) -> Result<(), AppErrorPayload> {
    state.engine_cancel.store(true, Ordering::Relaxed);
    state.logs.push(
        LogLevel::Warn,
        "engine",
        "Cancellation requested for active read-only engine operation.",
        None,
    );
    Ok(())
}

#[tauri::command]
pub fn list_engine_runs(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<EngineRunRecord>, AppErrorPayload> {
    state.db.list_engine_runs(limit.unwrap_or(50))
}

#[tauri::command]
pub async fn list_existing_rea_artifacts(
    state: State<'_, AppState>,
) -> Result<ReaArtifactListResponse, AppErrorPayload> {
    let settings = state.db.load_settings()?;
    let cached = state.db.load_engine_cache()?;
    let runs = state.db.list_engine_runs(50)?;
    let cancel = state.engine_cancel.clone();

    let resp = tokio::task::spawn_blocking(move || {
        scan_rea_artifacts(&settings, cached.health.as_ref(), &runs, &cancel)
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "ARTIFACT_LIST_JOIN_FAILED",
            "Artifact discovery task failed unexpectedly.",
            err.to_string(),
            "Retry refreshing Reports.",
            true,
        )
    })?;

    Ok(resp)
}

#[tauri::command]
pub async fn read_rea_artifact(
    artifact_id: String,
    state: State<'_, AppState>,
) -> Result<ReaArtifactContent, AppErrorPayload> {
    let settings = state.db.load_settings()?;
    let cached = state.db.load_engine_cache()?;
    let cancel = state.engine_cancel.clone();

    // If this is a local SQLite run, load it directly without spawning WSL.
    if let Some(run_id) = artifact_id.strip_prefix("run::") {
        let run = state.db.get_engine_run(run_id)?;
        return load_rea_artifact(
            &artifact_id,
            &settings,
            cached.health.as_ref(),
            |_| Ok(run.clone()),
            &cancel,
        );
    }

    let id_clone = artifact_id.clone();
    tokio::task::spawn_blocking(move || {
        load_rea_artifact(
            &id_clone,
            &settings,
            cached.health.as_ref(),
            |_| Ok(None),
            &cancel,
        )
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "ARTIFACT_READ_JOIN_FAILED",
            "Artifact preview task terminated unexpectedly.",
            err.to_string(),
            "Retry opening the artifact.",
            true,
        )
    })?
}

#[tauri::command]
pub async fn export_rea_artifact(
    artifact_id: String,
    destination_path: String,
    overwrite: bool,
    state: State<'_, AppState>,
) -> Result<String, AppErrorPayload> {
    let dest = validate_export_destination(&destination_path)?;
    if dest.exists() && !overwrite {
        return Err(AppErrorPayload::new(
            "EXPORT_FILE_EXISTS",
            "Destination file already exists.",
            format!("Refused silent overwrite at '{}'.", dest.display()),
            "Choose a new filename or explicitly confirm overwrite.",
            false,
        ));
    }

    let content = read_rea_artifact(artifact_id, state.clone()).await?;
    atomic_write_text_file(&dest, &content.content)?;
    let out_str = dest.to_string_lossy().to_string();
    state.logs.push(
        LogLevel::Info,
        "reports",
        format!(
            "Exported read-only report '{}' to '{}'.",
            content.title, out_str
        ),
        None,
    );
    Ok(out_str)
}

fn attach_run_to_project_manifest(
    manifest_path_str: &str,
    run: &EngineRunRecord,
) -> Result<String, AppErrorPayload> {
    let manifest_path = PathBuf::from(manifest_path_str);
    let (mut manifest, _migrated, disk_mtime_ms) = read_and_migrate_manifest(&manifest_path)?;

    // Save report JSON strictly in a sibling directory next to the `.antibits` file,
    // NEVER inside the imported source/input directory!
    let reports_dir = manifest_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("antibits_reports");
    fs::create_dir_all(&reports_dir).map_err(|err| {
        AppErrorPayload::new(
            "REPORT_DIR_CREATE_FAILED",
            "Could not create sibling project reports folder.",
            err.to_string(),
            "Check disk permissions.",
            true,
        )
    })?;
    let report_file = reports_dir.join(format!("{}.json", run.run_id));
    let pretty = serde_json::to_string_pretty(run).unwrap_or_else(|_| "{}".to_string());
    atomic_write_text_file(&report_file, &pretty)?;
    let report_path_str = report_file.to_string_lossy().to_string();

    manifest.execution_history.insert(
        0,
        ExecutionHistoryRef {
            job_id: run.run_id.clone(),
            operation: run
                .steps
                .iter()
                .map(|s| s.operation_id.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            status: format!("{:?}", run.status).to_lowercase(),
            started_at: run.started_at,
            finished_at: run.finished_at,
        },
    );
    manifest.execution_history.truncate(50);

    manifest.reports.insert(
        0,
        ReportRef {
            id: run.run_id.clone(),
            title: format!("Read-Only Inspection ({})", run.run_id),
            format: "json".to_string(),
            path: report_path_str.clone(),
            created_at: Utc::now(),
        },
    );
    manifest.reports.truncate(50);

    let _ = atomic_write_manifest(&manifest_path, &manifest, disk_mtime_ms)?;
    Ok(report_path_str)
}

fn validate_export_destination(raw: &str) -> Result<PathBuf, AppErrorPayload> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return Err(AppErrorPayload::new(
            "EXPORT_PATH_INVALID",
            "Export destination path is empty or contains invalid control characters.",
            format!("Invalid export path: '{trimmed}'"),
            "Select a valid file path.",
            false,
        ));
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(AppErrorPayload::new(
            "EXPORT_PATH_RELATIVE",
            "Export destination must be an absolute path.",
            format!("Relative export path rejected: '{trimmed}'"),
            "Provide an absolute Windows path.",
            false,
        ));
    }
    for comp in path.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(AppErrorPayload::new(
                "EXPORT_PATH_TRAVERSAL",
                "Parent directory traversal ('..') is not allowed in export paths.",
                format!("Traversal rejected: '{trimmed}'"),
                "Choose a canonical output file path.",
                false,
            ));
        }
    }
    Ok(path)
}

fn atomic_write_text_file(path: &Path, content: &str) -> Result<(), AppErrorPayload> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| {
            AppErrorPayload::new(
                "EXPORT_DIR_CREATE_FAILED",
                "Could not create export destination folder.",
                err.to_string(),
                "Verify directory permissions and disk space.",
                true,
            )
        })?;
    }
    let tmp_path = path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!(
            ".{}.tmp.{}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("export"),
            Uuid::new_v4()
        ));
    {
        let mut f = File::create(&tmp_path).map_err(|err| {
            AppErrorPayload::new(
                "EXPORT_WRITE_FAILED",
                "Could not create temporary export file.",
                err.to_string(),
                "Check disk permissions and free space.",
                true,
            )
        })?;
        f.write_all(content.as_bytes()).map_err(|err| {
            let _ = fs::remove_file(&tmp_path);
            AppErrorPayload::new(
                "EXPORT_WRITE_FAILED",
                "Failed writing exported report content.",
                err.to_string(),
                "Verify available disk space and retry.",
                true,
            )
        })?;
        f.sync_all().map_err(|err| {
            let _ = fs::remove_file(&tmp_path);
            AppErrorPayload::new(
                "EXPORT_SYNC_FAILED",
                "Failed flushing exported report to disk.",
                err.to_string(),
                "Retry export.",
                true,
            )
        })?;
    }
    fs::rename(&tmp_path, path).map_err(|err| {
        let _ = fs::remove_file(&tmp_path);
        AppErrorPayload::new(
            "EXPORT_RENAME_FAILED",
            "Could not finalize exported file atomically.",
            err.to_string(),
            "Verify the destination file is not locked by another application.",
            true,
        )
    })?;
    Ok(())
}

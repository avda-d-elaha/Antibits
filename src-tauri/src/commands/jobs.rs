use crate::commands::AppState;
use crate::configuration::AppSettings;
use crate::database::Database;
use crate::diagnostics::AppErrorPayload;
use crate::engine::path_bridge::win_to_wsl_path;
use crate::engine::types::{EngineConnectionState, EngineHealthReport};
use crate::jobs::{
    compute_job_controls, describe_stage_operation, inspect_rea_workspace_checkpoints,
    job_to_engine_run_record, run_single_stage, validate_pipeline_operation_ids,
    ActiveJobCloseAction, CheckpointsBundle, JobCheckpointRecord, JobLogsPage,
    JobRuntimeController, JobStageState, PipelineJobRecord, PipelineStageRecord,
    PrepareCloseResult, SubmitPipelineJobRequest,
};
use crate::logging::{LogLevel, LogRingBuffer};
use crate::projects::manifest::{
    atomic_write_manifest, compute_file_sha256, read_and_migrate_manifest,
};
use crate::projects::types::{CheckpointRef, ExecutionHistoryRef, ReportRef};
use chrono::Utc;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

fn make_job_id() -> String {
    format!(
        "JOB-{}",
        Uuid::new_v4().simple().to_string()[..10].to_uppercase()
    )
}

fn make_job_correlation_id() -> String {
    format!(
        "AB-JOB-{}",
        Uuid::new_v4().simple().to_string()[..8].to_uppercase()
    )
}

fn compute_job_dedup_key(
    project_id: Option<&str>,
    target_path: Option<&str>,
    operation_ids: &[String],
) -> String {
    let mut ops = operation_ids.to_vec();
    ops.sort();
    ops.dedup();
    format!(
        "{}|{}|{}",
        project_id.unwrap_or("none"),
        target_path.unwrap_or("none").to_lowercase(),
        ops.join(",")
    )
}

fn build_stages_for_job(
    job_id: &str,
    operation_ids: &[String],
    initial_state: JobStageState,
    skip_operation_ids: &[String],
) -> Result<Vec<PipelineStageRecord>, AppErrorPayload> {
    let mut stages = Vec::with_capacity(operation_ids.len());
    for (idx, op_id) in operation_ids.iter().enumerate() {
        let meta = describe_stage_operation(op_id).ok_or_else(|| {
            AppErrorPayload::new(
                "JOB_OPERATION_UNAVAILABLE",
                format!("Operation '{op_id}' is not supported for execution."),
                format!("Missing stage metadata for {op_id}"),
                "Select only verified read-only operations.",
                false,
            )
        })?;
        let skipped = skip_operation_ids.iter().any(|s| s == op_id);
        let status = if skipped {
            JobStageState::Skipped
        } else {
            initial_state.clone()
        };
        stages.push(PipelineStageRecord {
            id: format!("{job_id}-S{:02}", idx + 1),
            job_id: job_id.to_string(),
            stage_index: idx,
            operation_id: op_id.clone(),
            stage_name: meta.stage_name.to_string(),
            category: meta.category.to_string(),
            tool_in_use: meta.tool_in_use.to_string(),
            rea_subcommand: meta.rea_subcommand.to_string(),
            status,
            started_at: None,
            finished_at: None,
            duration_ms: 0,
            exit_code: None,
            progress_measurable: skipped,
            progress_percent: if skipped { Some(100) } else { None },
            message: if skipped {
                "Verified completed in prior checkpoint — skipped on resume.".to_string()
            } else if initial_state == JobStageState::WaitingForApproval {
                "Waiting for explicit user approval before execution.".to_string()
            } else {
                "Queued for execution.".to_string()
            },
            failure_reason: None,
            recovery_actions: Vec::new(),
            generated_artifacts: Vec::new(),
            output_json: None,
            raw_stdout: None,
            stderr_excerpt: None,
        });
    }
    Ok(stages)
}

fn ensure_engine_ready_for_job(
    db: &Database,
    settings: &AppSettings,
) -> Result<EngineHealthReport, AppErrorPayload> {
    if settings.engine.engine_mode == "offline-only" {
        return Err(AppErrorPayload::new(
            "JOB_ENGINE_OFFLINE",
            "Cannot start jobs while Offline-Only mode is enabled.",
            "settings.engine.engine_mode == 'offline-only'",
            "Switch Engine Connection Mode to 'WSL2 Read-Only Bridge' in Settings -> Engine and run Check Engine Health.",
            false,
        ));
    }
    let cached = db.load_engine_cache()?;
    let health = cached.health.ok_or_else(|| {
        AppErrorPayload::new(
            "JOB_ENGINE_UNVERIFIED",
            "Verify REA Autopilot connectivity before starting a pipeline job.",
            "No cached engine health snapshot in SQLite.",
            "Click 'Check Engine Health' in Operations / Execution Plan first.",
            true,
        )
    })?;
    if health.status.state != EngineConnectionState::ConnectedReadOnly {
        return Err(AppErrorPayload::new(
            "JOB_ENGINE_DISCONNECTED",
            "REA Autopilot engine is currently offline.",
            format!("Engine state: {:?}", health.status.state),
            "Click 'Check Engine Health' to reconnect. Previous job logs, checkpoints, and reports remain viewable offline.",
            true,
        ));
    }
    Ok(health)
}

fn spawn_job_worker(
    job_id: String,
    app: AppHandle,
    db: Arc<Database>,
    logs: Arc<LogRingBuffer>,
    runtime: Arc<JobRuntimeController>,
    settings: AppSettings,
    health: EngineHealthReport,
) {
    let ctrl = runtime.register_active(&job_id);
    tokio::spawn(async move {
        let jid = job_id.clone();
        let db_bg = db.clone();
        let logs_bg = logs.clone();
        let runtime_bg = runtime.clone();
        let app_bg = app.clone();

        let _ = tokio::task::spawn_blocking(move || {
            execute_job_stages_sync(&jid, &app_bg, &db_bg, &logs_bg, &ctrl, &settings, &health);
            runtime_bg.unregister(&jid);
        })
        .await;
    });
}

fn execute_job_stages_sync(
    job_id: &str,
    app: &AppHandle,
    db: &Database,
    logs: &LogRingBuffer,
    ctrl: &crate::jobs::ActiveJobControl,
    settings: &AppSettings,
    health: &EngineHealthReport,
) {
    let Ok(Some(mut job)) = db.get_pipeline_job(job_id) else {
        return;
    };

    let run_clock = Instant::now();
    let started_at = Utc::now();
    job.status = JobStageState::Running;
    job.started_at = Some(started_at);
    job.failure_reason = None;
    job.recovery_hint = None;
    let _ = db.update_pipeline_job_summary(&job);

    let emit_log = |stage_idx: Option<usize>, level: &str, cat: &str, msg: &str| {
        if let Ok(entry) = db.append_job_log(job_id, stage_idx, level, cat, msg) {
            let _ = app.emit("job://log", &entry);
        }
    };

    let emit_job = |db_ref: &Database| {
        if let Ok(Some(fresh)) = db_ref.get_pipeline_job(job_id) {
            let _ = app.emit("job://updated", &fresh);
        }
    };

    emit_log(
        None,
        "info",
        "pipeline",
        &format!(
            "Started pipeline job {} ({} stages, correlation {}) via WSL2 '{}'.",
            job.job_id, job.total_stages, job.correlation_id, health.wsl_distro
        ),
    );
    emit_job(db);

    // Optional read-only SHA-256 of target file for checkpoint integrity tracking
    let target_sha256 = job
        .target_path
        .as_deref()
        .map(Path::new)
        .filter(|p| p.is_file())
        .and_then(|p| compute_file_sha256(p).ok());

    let mut completed_ops: Vec<String> = job
        .stages
        .iter()
        .filter(|s| matches!(s.status, JobStageState::Completed | JobStageState::Skipped))
        .map(|s| s.operation_id.clone())
        .collect();

    let mut final_state = JobStageState::Completed;
    let mut final_failure: Option<String> = None;
    let mut final_hint: Option<String> = None;
    let mut halt_remaining = false;

    for idx in 0..job.stages.len() {
        if matches!(
            job.stages[idx].status,
            JobStageState::Skipped | JobStageState::Completed
        ) {
            emit_log(
                Some(idx),
                "info",
                "checkpoint",
                &format!(
                    "Stage {} ({}) already verified in checkpoint — skipped.",
                    idx + 1,
                    job.stages[idx].stage_name
                ),
            );
            continue;
        }

        if halt_remaining {
            let target_st = if final_state == JobStageState::Interrupted {
                JobStageState::Interrupted
            } else if final_state == JobStageState::Cancelled {
                JobStageState::Cancelled
            } else {
                JobStageState::Pending
            };
            job.stages[idx].status = target_st;
            job.stages[idx].message = "Not executed because an earlier stage halted.".to_string();
            let _ = db.update_pipeline_stage(&job.stages[idx]);
            continue;
        }

        // Transition stage to Running
        job.stages[idx].status = JobStageState::Running;
        job.stages[idx].started_at = Some(Utc::now());
        job.stages[idx].progress_measurable = false;
        job.stages[idx].progress_percent = None;
        job.stages[idx].message = format!("Executing {}...", job.stages[idx].tool_in_use);
        let _ = db.update_pipeline_stage(&job.stages[idx]);
        emit_log(
            Some(idx),
            "info",
            "stage",
            &format!(
                "Stage {}/{}: Running '{}' ({})",
                idx + 1,
                job.total_stages,
                job.stages[idx].stage_name,
                job.stages[idx].rea_subcommand
            ),
        );
        emit_job(db);

        let stage_res = run_single_stage(
            &job.stages[idx],
            job.target_path.as_deref(),
            settings,
            health,
            ctrl,
        );

        let finished = Utc::now();
        match stage_res {
            Ok(outcome) => {
                job.stages[idx].status = outcome.status.clone();
                job.stages[idx].finished_at = Some(finished);
                job.stages[idx].duration_ms = outcome.duration_ms;
                job.stages[idx].exit_code = outcome.exit_code;
                job.stages[idx].message = outcome.message.clone();
                job.stages[idx].failure_reason = outcome.failure_reason.clone();
                job.stages[idx].recovery_actions = outcome.recovery_actions;
                job.stages[idx].generated_artifacts = outcome.generated_artifacts;
                job.stages[idx].output_json = outcome.output_json;
                job.stages[idx].raw_stdout = outcome.raw_stdout;
                job.stages[idx].stderr_excerpt = outcome.stderr_excerpt;

                if outcome.status == JobStageState::Completed {
                    job.stages[idx].progress_measurable = true;
                    job.stages[idx].progress_percent = Some(100);
                    completed_ops.push(job.stages[idx].operation_id.clone());
                    job.completed_stages = job
                        .stages
                        .iter()
                        .filter(|s| {
                            matches!(s.status, JobStageState::Completed | JobStageState::Skipped)
                        })
                        .count();
                    let _ = db.update_pipeline_stage(&job.stages[idx]);
                    let _ = db.update_pipeline_job_summary(&job);

                    emit_log(
                        Some(idx),
                        "info",
                        "stage",
                        &format!(
                            "Stage {} completed in {} ms: {}",
                            idx + 1,
                            outcome.duration_ms,
                            outcome.message
                        ),
                    );

                    // Save stage checkpoint after each completed stage
                    let remaining_ops: Vec<String> = job.stages[(idx + 1)..]
                        .iter()
                        .filter(|s| {
                            !matches!(s.status, JobStageState::Completed | JobStageState::Skipped)
                        })
                        .map(|s| s.operation_id.clone())
                        .collect();
                    let cp = JobCheckpointRecord {
                        checkpoint_id: format!(
                            "CP-{}",
                            Uuid::new_v4().simple().to_string()[..8].to_uppercase()
                        ),
                        job_id: job.job_id.clone(),
                        label: format!("After Stage {}: {}", idx + 1, job.stages[idx].stage_name),
                        stage_index: idx + 1,
                        completed_operation_ids: completed_ops.clone(),
                        remaining_operation_ids: remaining_ops.clone(),
                        target_path: job.target_path.clone(),
                        target_sha256: target_sha256.clone(),
                        resumable: !remaining_ops.is_empty(),
                        notes: if remaining_ops.is_empty() {
                            "All pipeline stages verified complete.".to_string()
                        } else {
                            format!(
                                "{} stage(s) verified; {} remaining stage(s) resumable.",
                                completed_ops.len(),
                                remaining_ops.len()
                            )
                        },
                        created_at: Utc::now(),
                    };
                    let _ = db.save_job_checkpoint(&cp);
                    emit_job(db);
                } else {
                    let _ = db.update_pipeline_stage(&job.stages[idx]);
                    final_state = outcome.status.clone();
                    final_failure = outcome
                        .failure_reason
                        .clone()
                        .or(Some(outcome.message.clone()));
                    final_hint = Some(match outcome.status {
                        JobStageState::Interrupted => {
                            "Job was interrupted safely. Use Resume from Checkpoint to continue remaining stages.".to_string()
                        }
                        JobStageState::Cancelled => {
                            "Job stopped cleanly. Resume from last checkpoint or Retry from start.".to_string()
                        }
                        _ => "Inspect stage failure details and logs, verify Engine Health, then Resume from Checkpoint or Retry.".to_string(),
                    });
                    emit_log(
                        Some(idx),
                        if outcome.status == JobStageState::Failed {
                            "error"
                        } else {
                            "warn"
                        },
                        "stage",
                        &format!(
                            "Stage {} ended with {:?}: {}",
                            idx + 1,
                            outcome.status,
                            final_failure.as_deref().unwrap_or("")
                        ),
                    );

                    // Ensure a resumable checkpoint exists for remaining stages (including this halted stage)
                    let remaining_ops: Vec<String> = job.stages[idx..]
                        .iter()
                        .filter(|s| {
                            !matches!(s.status, JobStageState::Completed | JobStageState::Skipped)
                        })
                        .map(|s| s.operation_id.clone())
                        .collect();
                    if !remaining_ops.is_empty() {
                        let cp = JobCheckpointRecord {
                            checkpoint_id: format!(
                                "CP-{}",
                                Uuid::new_v4().simple().to_string()[..8].to_uppercase()
                            ),
                            job_id: job.job_id.clone(),
                            label: format!(
                                "Recovery Checkpoint before Stage {} ({:?})",
                                idx + 1,
                                outcome.status
                            ),
                            stage_index: idx,
                            completed_operation_ids: completed_ops.clone(),
                            remaining_operation_ids: remaining_ops,
                            target_path: job.target_path.clone(),
                            target_sha256: target_sha256.clone(),
                            resumable: true,
                            notes: format!(
                                "Captured automatically when stage {} transitioned to {:?}.",
                                idx + 1,
                                outcome.status
                            ),
                            created_at: Utc::now(),
                        };
                        let _ = db.save_job_checkpoint(&cp);
                    }
                    halt_remaining = true;
                    emit_job(db);
                }
            }
            Err(err) => {
                job.stages[idx].status = JobStageState::Failed;
                job.stages[idx].finished_at = Some(finished);
                job.stages[idx].message = err.message.clone();
                job.stages[idx].failure_reason = Some(err.technical_details.clone());
                job.stages[idx].recovery_actions = vec![err.suggested_recovery.clone()];
                let _ = db.update_pipeline_stage(&job.stages[idx]);
                final_state = JobStageState::Failed;
                final_failure = Some(err.message.clone());
                final_hint = Some(err.suggested_recovery.clone());
                emit_log(
                    Some(idx),
                    "error",
                    "stage",
                    &format!(
                        "Stage {} execution error [{}]: {}",
                        idx + 1,
                        err.code,
                        err.message
                    ),
                );
                halt_remaining = true;
                emit_job(db);
            }
        }
    }

    job.status = final_state.clone();
    job.finished_at = Some(Utc::now());
    job.duration_ms = run_clock.elapsed().as_millis() as u64;
    job.completed_stages = job
        .stages
        .iter()
        .filter(|s| matches!(s.status, JobStageState::Completed | JobStageState::Skipped))
        .count();
    job.failure_reason = final_failure;
    job.recovery_hint = final_hint;

    // Persist compatible EngineRunRecord so ReportsView -> Open Results works immediately & offline!
    let run_record = job_to_engine_run_record(&job);
    let _ = db.save_engine_run(&run_record);

    // Optional atomic attachment to active `.antibits` project manifest (never touches original inputs!)
    if job.attach_to_manifest {
        if let Some(ref manifest_path) = job.manifest_path {
            if let Ok(saved_path) = attach_job_to_manifest(manifest_path, &job) {
                job.saved_report_path = Some(saved_path);
            }
        }
    }

    let _ = db.update_pipeline_job_summary(&job);
    emit_log(
        None,
        if final_state == JobStageState::Completed {
            "info"
        } else {
            "warn"
        },
        "pipeline",
        &format!(
            "Pipeline job {} finished ({:?}): {}/{} stages completed in {} ms.",
            job.job_id, job.status, job.completed_stages, job.total_stages, job.duration_ms
        ),
    );

    logs.push(
        if final_state == JobStageState::Completed {
            LogLevel::Info
        } else {
            LogLevel::Warn
        },
        "jobs",
        format!(
            "Job {} finished ({:?}, {}/{} stages, {} ms).",
            job.job_id, job.status, job.completed_stages, job.total_stages, job.duration_ms
        ),
        Some(job.correlation_id.clone()),
    );

    emit_job(db);
}

fn attach_job_to_manifest(
    manifest_path_str: &str,
    job: &PipelineJobRecord,
) -> Result<String, AppErrorPayload> {
    let manifest_path = PathBuf::from(manifest_path_str);
    let (mut manifest, _migrated, disk_mtime_ms) = read_and_migrate_manifest(&manifest_path)?;

    let reports_dir = manifest_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("antibits_reports");
    fs::create_dir_all(&reports_dir).map_err(|err| {
        AppErrorPayload::new(
            "JOB_REPORT_DIR_FAILED",
            "Could not create sibling project reports folder.",
            err.to_string(),
            "Check folder permissions.",
            true,
        )
    })?;
    let report_file = reports_dir.join(format!("{}.json", job.job_id));
    let pretty = serde_json::to_string_pretty(&job_to_engine_run_record(job))
        .unwrap_or_else(|_| "{}".to_string());

    let tmp_path = reports_dir.join(format!(".{}.tmp.{}", job.job_id, Uuid::new_v4()));
    {
        let mut f = File::create(&tmp_path).map_err(|err| {
            AppErrorPayload::new(
                "JOB_REPORT_WRITE_FAILED",
                "Failed writing sibling project report.",
                err.to_string(),
                "Check disk space.",
                true,
            )
        })?;
        f.write_all(pretty.as_bytes()).map_err(|err| {
            let _ = fs::remove_file(&tmp_path);
            AppErrorPayload::new(
                "JOB_REPORT_WRITE_FAILED",
                "Failed writing sibling project report.",
                err.to_string(),
                "Check disk space.",
                true,
            )
        })?;
        let _ = f.sync_all();
    }
    fs::rename(&tmp_path, &report_file).map_err(|err| {
        let _ = fs::remove_file(&tmp_path);
        AppErrorPayload::new(
            "JOB_REPORT_RENAME_FAILED",
            "Failed committing report atomically.",
            err.to_string(),
            "Retry.",
            true,
        )
    })?;
    let report_path_str = report_file.to_string_lossy().to_string();

    manifest.execution_history.insert(
        0,
        ExecutionHistoryRef {
            job_id: job.job_id.clone(),
            operation: job.title.clone(),
            status: job.status.as_db_str().to_string(),
            started_at: job.started_at.unwrap_or(job.created_at),
            finished_at: job.finished_at,
        },
    );
    manifest.execution_history.truncate(50);

    manifest.reports.insert(
        0,
        ReportRef {
            id: job.job_id.clone(),
            title: format!("Pipeline Report — {} ({})", job.title, job.job_id),
            format: "json".to_string(),
            path: report_path_str.clone(),
            created_at: Utc::now(),
        },
    );
    manifest.reports.truncate(50);

    manifest.checkpoints.insert(
        0,
        CheckpointRef {
            id: format!("CP-{}", job.job_id),
            label: format!(
                "{} ({}/{} stages)",
                job.title, job.completed_stages, job.total_stages
            ),
            stage: job.status.as_db_str().to_string(),
            created_at: Utc::now(),
        },
    );
    manifest.checkpoints.truncate(50);

    let _ = atomic_write_manifest(&manifest_path, &manifest, disk_mtime_ms)?;
    Ok(report_path_str)
}

#[tauri::command]
pub async fn submit_pipeline_job(
    request: SubmitPipelineJobRequest,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PipelineJobRecord, AppErrorPayload> {
    validate_pipeline_operation_ids(&request.operation_ids)?;

    if let Some(wp) = request
        .target_path
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        let _ = win_to_wsl_path(wp)?;
    }

    let settings = state.db.load_settings()?;
    let health = ensure_engine_ready_for_job(&state.db, &settings)?;

    let dedup_key = compute_job_dedup_key(
        request.project_id.as_deref(),
        request.target_path.as_deref(),
        &request.operation_ids,
    );
    if let Some(existing_id) = state.db.has_active_pipeline_job_for_dedup(&dedup_key)? {
        return Err(AppErrorPayload::new(
            "JOB_DUPLICATE_ACTIVE",
            format!("An identical job ({existing_id}) is already active or awaiting approval."),
            format!("Duplicate job submission blocked for dedup_key={dedup_key}"),
            "Inspect the existing job in Operation Progress instead of submitting duplicates.",
            false,
        ));
    }

    let needs_approval =
        settings.privacy_security.require_execution_approval && !request.pre_approved;

    if !needs_approval {
        let active_count = state.job_runtime.active_count();
        if active_count >= settings.performance.max_concurrent_jobs as usize {
            return Err(AppErrorPayload::new(
                "JOB_CONCURRENCY_LIMIT",
                format!(
                    "Maximum concurrent job limit ({}) reached.",
                    settings.performance.max_concurrent_jobs
                ),
                format!("Active jobs: {active_count}"),
                "Wait for an active job to finish or raise Max Concurrent Jobs in Settings -> Performance.",
                true,
            ));
        }
    }

    let now = Utc::now();
    let job_id = make_job_id();
    let correlation_id = make_job_correlation_id();
    let initial_status = if needs_approval {
        JobStageState::WaitingForApproval
    } else {
        JobStageState::Queued
    };
    let stages =
        build_stages_for_job(&job_id, &request.operation_ids, initial_status.clone(), &[])?;

    let target_label = request
        .target_path
        .as_deref()
        .and_then(|p| {
            Path::new(p)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
        })
        .unwrap_or_else(|| "Engine Environment".to_string());
    let title = request
        .title
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("Read-Only Pipeline — {target_label}"));

    let job = PipelineJobRecord {
        job_id: job_id.clone(),
        correlation_id: correlation_id.clone(),
        dedup_key,
        title,
        project_id: request.project_id,
        project_name: request.project_name,
        manifest_path: request.manifest_path,
        target_path: request.target_path,
        target_input_kind: request.target_input_kind,
        mode: request.mode,
        preset_name: request.preset_name,
        controls: compute_job_controls(&initial_status, &[], false),
        status: initial_status.clone(),
        requires_approval: needs_approval,
        approved_at: if needs_approval { None } else { Some(now) },
        started_at: None,
        finished_at: None,
        duration_ms: 0,
        completed_stages: 0,
        total_stages: stages.len(),
        failure_reason: None,
        recovery_hint: if needs_approval {
            Some("Review stages and click 'Approve & Start' to execute.".to_string())
        } else {
            None
        },
        resumed_from_checkpoint_id: None,
        saved_report_path: None,
        attach_to_manifest: request.attach_to_project_manifest,
        created_at: now,
        updated_at: now,
        stages,
        checkpoints: Vec::new(),
    };

    state.db.insert_pipeline_job(&job)?;
    let _ = state.db.append_job_log(
        &job_id,
        None,
        "info",
        "submission",
        if needs_approval {
            "Job persisted in waiting_for_approval state per Privacy & Security approval policy."
        } else {
            "Job persisted and queued for immediate execution."
        },
    );

    state.logs.push(
        LogLevel::Info,
        "jobs",
        format!("Submitted pipeline job {} ({:?}).", job.job_id, job.status),
        Some(correlation_id),
    );

    let fresh = state.db.get_pipeline_job(&job_id)?.unwrap_or(job);
    let _ = app.emit("job://updated", &fresh);

    if !needs_approval {
        spawn_job_worker(
            job_id,
            app,
            state.db.clone(),
            state.logs.clone(),
            state.job_runtime.clone(),
            settings,
            health,
        );
    }

    Ok(fresh)
}

#[tauri::command]
pub async fn approve_and_start_job(
    job_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PipelineJobRecord, AppErrorPayload> {
    let mut job = state.db.get_pipeline_job(&job_id)?.ok_or_else(|| {
        AppErrorPayload::new(
            "JOB_NOT_FOUND",
            "Requested job could not be found.",
            format!("No pipeline_jobs row for {job_id}"),
            "Refresh the job list.",
            false,
        )
    })?;

    if !matches!(
        job.status,
        JobStageState::WaitingForApproval | JobStageState::Pending
    ) {
        return Err(AppErrorPayload::new(
            "JOB_INVALID_TRANSITION",
            format!(
                "Job {} cannot be started from state {:?}.",
                job.job_id, job.status
            ),
            format!("Attempted approve_and_start on {:?}", job.status),
            "Use Retry or Resume from Checkpoint for completed/terminated jobs.",
            false,
        ));
    }

    let settings = state.db.load_settings()?;
    let health = ensure_engine_ready_for_job(&state.db, &settings)?;
    if state.job_runtime.active_count() >= settings.performance.max_concurrent_jobs as usize {
        return Err(AppErrorPayload::new(
            "JOB_CONCURRENCY_LIMIT",
            format!(
                "Maximum concurrent job limit ({}) reached.",
                settings.performance.max_concurrent_jobs
            ),
            "Active concurrency cap reached.",
            "Wait for an active job to finish or adjust Settings -> Performance.",
            true,
        ));
    }

    job.status = JobStageState::Queued;
    job.approved_at = Some(Utc::now());
    job.recovery_hint = None;
    state.db.update_pipeline_job_summary(&job)?;
    for stage in &mut job.stages {
        if matches!(
            stage.status,
            JobStageState::WaitingForApproval | JobStageState::Pending
        ) {
            stage.status = JobStageState::Queued;
            stage.message = "Approved — queued for execution.".to_string();
            state.db.update_pipeline_stage(stage)?;
        }
    }

    let _ = state.db.append_job_log(
        &job_id,
        None,
        "info",
        "approval",
        "Explicit user approval recorded. Starting pipeline execution.",
    );
    let fresh = state.db.get_pipeline_job(&job_id)?.unwrap_or(job);
    let _ = app.emit("job://updated", &fresh);

    spawn_job_worker(
        job_id,
        app,
        state.db.clone(),
        state.logs.clone(),
        state.job_runtime.clone(),
        settings,
        health,
    );

    Ok(fresh)
}

#[tauri::command]
pub fn stop_pipeline_job(
    job_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PipelineJobRecord, AppErrorPayload> {
    let mut job = state.db.get_pipeline_job(&job_id)?.ok_or_else(|| {
        AppErrorPayload::new(
            "JOB_NOT_FOUND",
            "Requested job was not found.",
            format!("Unknown job_id: {job_id}"),
            "Refresh the jobs list.",
            false,
        )
    })?;

    if state.job_runtime.request_stop(&job_id, false) {
        let _ = state.db.append_job_log(
            &job_id,
            None,
            "warn",
            "control",
            "Stop requested by user — terminating active WSL subprocess cleanly.",
        );
        state.logs.push(
            LogLevel::Warn,
            "jobs",
            format!("Stop requested for active job {job_id}."),
            Some(job.correlation_id.clone()),
        );
    } else if matches!(
        job.status,
        JobStageState::WaitingForApproval | JobStageState::Pending | JobStageState::Queued
    ) {
        job.status = JobStageState::Cancelled;
        job.finished_at = Some(Utc::now());
        job.failure_reason = Some("Cancelled before execution started.".to_string());
        state.db.update_pipeline_job_summary(&job)?;
        for s in &mut job.stages {
            if matches!(
                s.status,
                JobStageState::WaitingForApproval | JobStageState::Pending | JobStageState::Queued
            ) {
                s.status = JobStageState::Cancelled;
                s.message = "Cancelled by user.".to_string();
                state.db.update_pipeline_stage(s)?;
            }
        }
        let _ = state.db.append_job_log(
            &job_id,
            None,
            "warn",
            "control",
            "Job cancelled by user prior to execution.",
        );
    }

    let fresh = state.db.get_pipeline_job(&job_id)?.unwrap_or(job);
    let _ = app.emit("job://updated", &fresh);
    Ok(fresh)
}

#[tauri::command]
pub async fn retry_pipeline_job(
    job_id: String,
    from_checkpoint: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PipelineJobRecord, AppErrorPayload> {
    let original = state.db.get_pipeline_job(&job_id)?.ok_or_else(|| {
        AppErrorPayload::new(
            "JOB_NOT_FOUND",
            "Original job not found for retry.",
            format!("No pipeline job with id {job_id}"),
            "Refresh the jobs list.",
            false,
        )
    })?;

    if from_checkpoint {
        if let Some(cp) = original
            .checkpoints
            .iter()
            .find(|c| c.resumable && !c.remaining_operation_ids.is_empty())
        {
            return resume_job_from_checkpoint(cp.checkpoint_id.clone(), app, state).await;
        }
    }

    let operation_ids: Vec<String> = original
        .stages
        .iter()
        .map(|s| s.operation_id.clone())
        .collect();
    submit_pipeline_job(
        SubmitPipelineJobRequest {
            title: Some(format!("Retry: {}", original.title)),
            operation_ids,
            mode: original.mode,
            preset_name: original.preset_name,
            project_id: original.project_id,
            project_name: original.project_name,
            manifest_path: original.manifest_path,
            target_path: original.target_path,
            target_input_kind: original.target_input_kind,
            attach_to_project_manifest: original.attach_to_manifest,
            pre_approved: true,
        },
        app,
        state,
    )
    .await
}

#[tauri::command]
pub async fn resume_job_from_checkpoint(
    checkpoint_id: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PipelineJobRecord, AppErrorPayload> {
    let cp = state.db.get_checkpoint(&checkpoint_id)?.ok_or_else(|| {
        AppErrorPayload::new(
            "CHECKPOINT_NOT_FOUND",
            "Selected checkpoint could not be found.",
            format!("No checkpoint row for {checkpoint_id}"),
            "Refresh Checkpoints list.",
            false,
        )
    })?;

    if !cp.resumable || cp.remaining_operation_ids.is_empty() {
        return Err(AppErrorPayload::new(
            "CHECKPOINT_NOT_RESUMABLE",
            "This checkpoint has no remaining stages to resume.",
            format!("Checkpoint {} is terminal/completed.", cp.checkpoint_id),
            "Use Retry Job if you want to re-run all stages from scratch.",
            false,
        ));
    }

    let original = state.db.get_pipeline_job(&cp.job_id)?.ok_or_else(|| {
        AppErrorPayload::new(
            "JOB_NOT_FOUND",
            "Parent job for this checkpoint could not be found.",
            format!("Missing parent job {}", cp.job_id),
            "Submit a new job from Execution Plan.",
            false,
        )
    })?;

    let settings = state.db.load_settings()?;
    let health = ensure_engine_ready_for_job(&state.db, &settings)?;

    let all_ops: Vec<String> = original
        .stages
        .iter()
        .map(|s| s.operation_id.clone())
        .collect();
    validate_pipeline_operation_ids(&all_ops)?;

    // Verify if target file fingerprint changed since checkpoint was recorded
    let mut drift_warning: Option<String> = None;
    if let (Some(ref prev_hash), Some(ref path_str)) = (&cp.target_sha256, &cp.target_path) {
        if let Ok(cur_hash) = compute_file_sha256(Path::new(path_str)) {
            if &cur_hash != prev_hash {
                drift_warning = Some(
                    "Target file SHA-256 changed since checkpoint creation; remaining stages will run against the current file.".to_string(),
                );
            }
        }
    }

    let now = Utc::now();
    let new_job_id = make_job_id();
    let correlation_id = make_job_correlation_id();
    let stages = build_stages_for_job(
        &new_job_id,
        &all_ops,
        JobStageState::Queued,
        &cp.completed_operation_ids,
    )?;
    let already_done = stages
        .iter()
        .filter(|s| s.status == JobStageState::Skipped)
        .count();

    let resumed_job = PipelineJobRecord {
        job_id: new_job_id.clone(),
        correlation_id: correlation_id.clone(),
        dedup_key: compute_job_dedup_key(
            original.project_id.as_deref(),
            original.target_path.as_deref(),
            &all_ops,
        ),
        title: format!("Resumed: {}", original.title),
        project_id: original.project_id,
        project_name: original.project_name,
        manifest_path: original.manifest_path,
        target_path: original.target_path,
        target_input_kind: original.target_input_kind,
        mode: original.mode,
        preset_name: original.preset_name,
        controls: compute_job_controls(&JobStageState::Queued, &[], false),
        status: JobStageState::Queued,
        requires_approval: false,
        approved_at: Some(now),
        started_at: None,
        finished_at: None,
        duration_ms: 0,
        completed_stages: already_done,
        total_stages: stages.len(),
        failure_reason: None,
        recovery_hint: None,
        resumed_from_checkpoint_id: Some(cp.checkpoint_id.clone()),
        saved_report_path: None,
        attach_to_manifest: original.attach_to_manifest,
        created_at: now,
        updated_at: now,
        stages,
        checkpoints: Vec::new(),
    };

    state.db.insert_pipeline_job(&resumed_job)?;
    let _ = state.db.append_job_log(
        &new_job_id,
        None,
        "info",
        "checkpoint",
        &format!(
            "Resumed from checkpoint {} (parent job {}): skipping {} verified completed stage(s).",
            cp.checkpoint_id, cp.job_id, already_done
        ),
    );
    if let Some(ref warn) = drift_warning {
        let _ = state
            .db
            .append_job_log(&new_job_id, None, "warn", "checkpoint", warn);
    }

    let fresh = state
        .db
        .get_pipeline_job(&new_job_id)?
        .unwrap_or(resumed_job);
    let _ = app.emit("job://updated", &fresh);

    spawn_job_worker(
        new_job_id,
        app,
        state.db.clone(),
        state.logs.clone(),
        state.job_runtime.clone(),
        settings,
        health,
    );

    Ok(fresh)
}

#[tauri::command]
pub fn list_pipeline_jobs(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<PipelineJobRecord>, AppErrorPayload> {
    state.db.list_pipeline_jobs(limit.unwrap_or(50))
}

#[tauri::command]
pub fn get_pipeline_job(
    job_id: String,
    state: State<'_, AppState>,
) -> Result<Option<PipelineJobRecord>, AppErrorPayload> {
    state.db.get_pipeline_job(&job_id)
}

#[tauri::command]
pub fn get_job_logs(
    job_id: String,
    offset: Option<usize>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<JobLogsPage, AppErrorPayload> {
    state
        .db
        .get_job_logs_page(&job_id, offset.unwrap_or(0), limit.unwrap_or(100))
}

#[tauri::command]
pub async fn list_job_checkpoints(
    state: State<'_, AppState>,
) -> Result<CheckpointsBundle, AppErrorPayload> {
    let antibits_checkpoints = state.db.list_all_checkpoints(100)?;
    let settings = state.db.load_settings()?;
    let cached = state.db.load_engine_cache()?;
    let cancel = state.engine_cancel.clone();

    let (rea_workspaces, wsl_online, notes) = tokio::task::spawn_blocking(move || {
        inspect_rea_workspace_checkpoints(&settings, cached.health.as_ref(), &cancel)
    })
    .await
    .map_err(|err| {
        AppErrorPayload::new(
            "CHECKPOINT_PROBE_JOIN_FAILED",
            "REA checkpoint inspection task terminated unexpectedly.",
            err.to_string(),
            "Retry refreshing Checkpoints.",
            true,
        )
    })?;

    Ok(CheckpointsBundle {
        antibits_checkpoints,
        rea_workspaces,
        wsl_online,
        notes,
    })
}

#[tauri::command]
pub async fn prepare_close_with_active_jobs(
    action: ActiveJobCloseAction,
    state: State<'_, AppState>,
) -> Result<PrepareCloseResult, AppErrorPayload> {
    let as_interrupted = action == ActiveJobCloseAction::InterruptAll;
    let affected = state.job_runtime.stop_all(as_interrupted);

    // Wait briefly (up to 3 seconds) for active worker threads to finish persisting cleanly
    let deadline = Instant::now() + Duration::from_secs(3);
    while state.job_runtime.active_count() > 0 && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(60)).await;
    }

    // If any job remained active after timeout, run the recovery sweep so nothing is abandoned
    let extra = if state.db.count_active_pipeline_jobs().unwrap_or(0) > 0 {
        state
            .db
            .recover_interrupted_jobs_on_startup()
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut all_ids = affected;
    for id in extra {
        if !all_ids.contains(&id) {
            all_ids.push(id);
        }
    }

    let checkpoints_saved = if as_interrupted { all_ids.len() } else { 0 };
    state.logs.push(
        LogLevel::Warn,
        "jobs",
        format!(
            "Safe shutdown completed ({:?}): handled {} active job(s).",
            action,
            all_ids.len()
        ),
        None,
    );

    Ok(PrepareCloseResult {
        summary: format!(
            "Safely handled {} active job(s) before closing ({:?}).",
            all_ids.len(),
            action
        ),
        affected_job_ids: all_ids,
        checkpoints_saved,
        safe_to_close: true,
    })
}

use crate::database::Database;
use crate::diagnostics::AppErrorPayload;
use crate::engine::types::OperationSelectionMode;
use crate::jobs::types::{
    compute_job_controls, JobCheckpointRecord, JobLogEntry, JobLogsPage, JobStageState,
    PipelineJobRecord, PipelineStageRecord,
};
use chrono::{DateTime, Utc};
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

impl Database {
    /// Sweeps persisted jobs left in `running` or `queued` state after an unexpected
    /// process termination, marks them `interrupted`, and creates a verified resumable
    /// checkpoint capturing all completed stages. Never silently abandons work.
    pub fn recover_interrupted_jobs_on_startup(&self) -> Result<Vec<String>, AppErrorPayload> {
        let active_ids: Vec<String> = {
            let guard = self.lock_conn("recover_interrupted_jobs_query")?;
            let mut stmt = guard
                .prepare("SELECT job_id FROM pipeline_jobs WHERE status IN ('running', 'queued')")
                .map_err(|err| {
                    AppErrorPayload::new(
                        "JOB_RECOVERY_QUERY_FAILED",
                        "Failed checking for interrupted jobs on startup.",
                        err.to_string(),
                        "Inspect SQLite logs.",
                        true,
                    )
                })?;
            let rows = stmt
                .query_map([], |r| r.get::<_, String>(0))
                .map_err(|err| {
                    AppErrorPayload::new(
                        "JOB_RECOVERY_ITER_FAILED",
                        "Failed iterating interrupted jobs.",
                        err.to_string(),
                        "Retry launching Antibits.",
                        true,
                    )
                })?;
            rows.flatten().collect()
        };

        let mut recovered = Vec::new();
        for job_id in active_ids {
            let Some(job) = self.get_pipeline_job(&job_id)? else {
                continue;
            };
            let now = Utc::now();
            let now_str = now.to_rfc3339();
            let completed_ops: Vec<String> = job
                .stages
                .iter()
                .filter(|s| matches!(s.status, JobStageState::Completed | JobStageState::Skipped))
                .map(|s| s.operation_id.clone())
                .collect();
            let remaining_ops: Vec<String> = job
                .stages
                .iter()
                .filter(|s| !matches!(s.status, JobStageState::Completed | JobStageState::Skipped))
                .map(|s| s.operation_id.clone())
                .collect();

            {
                let mut guard = self.lock_conn("recover_interrupted_jobs_tx")?;
                let tx = guard.transaction().map_err(|err| {
                    AppErrorPayload::new(
                        "JOB_RECOVERY_TX_FAILED",
                        "Failed starting recovery transaction.",
                        err.to_string(),
                        "Restart Antibits.",
                        true,
                    )
                })?;

                tx.execute(
                    "UPDATE pipeline_jobs
                     SET status = 'interrupted',
                         finished_at = ?2,
                         failure_reason = 'Application shut down unexpectedly while this job was active.',
                         recovery_hint = 'Use Resume from Checkpoint to continue remaining stages or Retry Job from start.',
                         updated_at = ?2
                     WHERE job_id = ?1",
                    params![job_id, now_str],
                )
                .map_err(|err| {
                    AppErrorPayload::new(
                        "JOB_RECOVERY_UPDATE_FAILED",
                        "Failed marking interrupted job during recovery.",
                        err.to_string(),
                        "Retry.",
                        true,
                    )
                })?;

                tx.execute(
                    "UPDATE pipeline_job_stages
                     SET status = 'interrupted',
                         finished_at = COALESCE(finished_at, ?2),
                         failure_reason = 'Interrupted by unexpected application shutdown.',
                         message = 'Stage did not complete before shutdown; checkpoint saved.',
                         recovery_actions_json = ?3
                     WHERE job_id = ?1 AND status IN ('running', 'queued')",
                    params![
                        job_id,
                        now_str,
                        serde_json::to_string(&["Resume from Checkpoint", "Retry Job"])
                            .unwrap_or_else(|_| "[]".to_string())
                    ],
                )
                .map_err(|err| {
                    AppErrorPayload::new(
                        "JOB_RECOVERY_STAGE_UPDATE_FAILED",
                        "Failed updating interrupted stage status.",
                        err.to_string(),
                        "Retry.",
                        true,
                    )
                })?;

                if !remaining_ops.is_empty() {
                    let cp_id = format!(
                        "CP-REC-{}",
                        Uuid::new_v4().simple().to_string()[..8].to_uppercase()
                    );
                    tx.execute(
                        "INSERT INTO pipeline_checkpoints (
                           checkpoint_id, job_id, label, stage_index,
                           completed_operation_ids_json, remaining_operation_ids_json,
                           target_path, target_sha256, resumable, notes, created_at
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, 1, ?8, ?9)",
                        params![
                            cp_id,
                            job_id,
                            format!(
                                "Shutdown Recovery ({}/{} stages completed)",
                                completed_ops.len(),
                                job.total_stages
                            ),
                            completed_ops.len() as i64,
                            serde_json::to_string(&completed_ops).unwrap_or_else(|_| "[]".into()),
                            serde_json::to_string(&remaining_ops).unwrap_or_else(|_| "[]".into()),
                            job.target_path,
                            "Auto-generated during startup recovery after unexpected termination.",
                            now_str
                        ],
                    )
                    .map_err(|err| {
                        AppErrorPayload::new(
                            "JOB_RECOVERY_CP_FAILED",
                            "Failed writing recovery checkpoint.",
                            err.to_string(),
                            "Retry.",
                            true,
                        )
                    })?;
                }

                tx.commit().map_err(|err| {
                    AppErrorPayload::new(
                        "JOB_RECOVERY_COMMIT_FAILED",
                        "Failed committing interrupted job recovery.",
                        err.to_string(),
                        "Retry.",
                        true,
                    )
                })?;
            }

            let _ = self.append_job_log(
                &job_id,
                None,
                "warn",
                "recovery",
                "Detected unexpected shutdown while job was active. Marked interrupted and preserved resumable checkpoint.",
            );
            recovered.push(job_id);
        }

        Ok(recovered)
    }

    pub fn has_active_pipeline_job_for_dedup(
        &self,
        dedup_key: &str,
    ) -> Result<Option<String>, AppErrorPayload> {
        let guard = self.lock_conn("has_active_pipeline_job_for_dedup")?;
        guard
            .query_row(
                "SELECT job_id FROM pipeline_jobs
                 WHERE dedup_key = ?1 AND status IN ('waiting_for_approval', 'queued', 'running')
                 LIMIT 1",
                params![dedup_key],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(|err| {
                AppErrorPayload::new(
                    "JOB_DEDUP_CHECK_FAILED",
                    "Failed verifying duplicate job submission guard.",
                    err.to_string(),
                    "Retry job submission.",
                    true,
                )
            })
    }

    pub fn count_active_pipeline_jobs(&self) -> Result<usize, AppErrorPayload> {
        let guard = self.lock_conn("count_active_pipeline_jobs")?;
        let count: i64 = guard
            .query_row(
                "SELECT COUNT(1) FROM pipeline_jobs WHERE status IN ('queued', 'running')",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        Ok(count.max(0) as usize)
    }

    pub fn insert_pipeline_job(&self, job: &PipelineJobRecord) -> Result<(), AppErrorPayload> {
        let mode_str = serde_json::to_string(&job.mode)
            .map(|s| s.trim_matches('"').to_string())
            .unwrap_or_else(|_| "recommended".to_string());

        let mut guard = self.lock_conn("insert_pipeline_job")?;
        let tx = guard.transaction().map_err(|err| {
            AppErrorPayload::new(
                "JOB_TX_FAILED",
                "Failed starting job persistence transaction.",
                err.to_string(),
                "Check local storage and retry.",
                true,
            )
        })?;

        tx.execute(
            "INSERT INTO pipeline_jobs (
               job_id, correlation_id, dedup_key, title, project_id, project_name, manifest_path,
               target_path, target_input_kind, mode, preset_name, status, requires_approval,
               approved_at, started_at, finished_at, duration_ms, completed_stages, total_stages,
               failure_reason, recovery_hint, resumed_from_checkpoint_id, saved_report_path,
               attach_to_manifest, created_at, updated_at
             ) VALUES (
               ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
               ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26
             )",
            params![
                job.job_id,
                job.correlation_id,
                job.dedup_key,
                job.title,
                job.project_id,
                job.project_name,
                job.manifest_path,
                job.target_path,
                job.target_input_kind,
                mode_str,
                job.preset_name,
                job.status.as_db_str(),
                if job.requires_approval { 1 } else { 0 },
                job.approved_at.map(|d| d.to_rfc3339()),
                job.started_at.map(|d| d.to_rfc3339()),
                job.finished_at.map(|d| d.to_rfc3339()),
                job.duration_ms as i64,
                job.completed_stages as i64,
                job.total_stages as i64,
                job.failure_reason,
                job.recovery_hint,
                job.resumed_from_checkpoint_id,
                job.saved_report_path,
                if job.attach_to_manifest { 1 } else { 0 },
                job.created_at.to_rfc3339(),
                job.updated_at.to_rfc3339(),
            ],
        )
        .map_err(|err| {
            AppErrorPayload::new(
                "JOB_INSERT_FAILED",
                "Failed saving pipeline job to SQLite.",
                err.to_string(),
                "Check disk space and retry.",
                true,
            )
        })?;

        for stage in &job.stages {
            tx.execute(
                "INSERT INTO pipeline_job_stages (
                   id, job_id, stage_index, operation_id, stage_name, category, tool_in_use,
                   rea_subcommand, status, started_at, finished_at, duration_ms, exit_code,
                   progress_measurable, progress_percent, message, failure_reason,
                   recovery_actions_json, artifacts_json, output_json, raw_stdout, stderr_excerpt
                 ) VALUES (
                   ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                   ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22
                 )",
                params![
                    stage.id,
                    stage.job_id,
                    stage.stage_index as i64,
                    stage.operation_id,
                    stage.stage_name,
                    stage.category,
                    stage.tool_in_use,
                    stage.rea_subcommand,
                    stage.status.as_db_str(),
                    stage.started_at.map(|d| d.to_rfc3339()),
                    stage.finished_at.map(|d| d.to_rfc3339()),
                    stage.duration_ms as i64,
                    stage.exit_code,
                    if stage.progress_measurable { 1 } else { 0 },
                    stage.progress_percent.map(|p| p as i64),
                    stage.message,
                    stage.failure_reason,
                    serde_json::to_string(&stage.recovery_actions).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&stage.generated_artifacts)
                        .unwrap_or_else(|_| "[]".into()),
                    stage
                        .output_json
                        .as_ref()
                        .and_then(|v| serde_json::to_string(v).ok()),
                    stage.raw_stdout,
                    stage.stderr_excerpt,
                ],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "JOB_STAGE_INSERT_FAILED",
                    "Failed saving pipeline stage to SQLite.",
                    err.to_string(),
                    "Retry job submission.",
                    true,
                )
            })?;
        }

        tx.commit().map_err(|err| {
            AppErrorPayload::new(
                "JOB_COMMIT_FAILED",
                "Failed committing pipeline job record.",
                err.to_string(),
                "Check disk space and retry.",
                true,
            )
        })?;
        Ok(())
    }

    pub fn update_pipeline_job_summary(
        &self,
        job: &PipelineJobRecord,
    ) -> Result<(), AppErrorPayload> {
        let guard = self.lock_conn("update_pipeline_job_summary")?;
        guard
            .execute(
                "UPDATE pipeline_jobs
                 SET status = ?2,
                     approved_at = ?3,
                     started_at = ?4,
                     finished_at = ?5,
                     duration_ms = ?6,
                     completed_stages = ?7,
                     failure_reason = ?8,
                     recovery_hint = ?9,
                     saved_report_path = ?10,
                     updated_at = ?11
                 WHERE job_id = ?1",
                params![
                    job.job_id,
                    job.status.as_db_str(),
                    job.approved_at.map(|d| d.to_rfc3339()),
                    job.started_at.map(|d| d.to_rfc3339()),
                    job.finished_at.map(|d| d.to_rfc3339()),
                    job.duration_ms as i64,
                    job.completed_stages as i64,
                    job.failure_reason,
                    job.recovery_hint,
                    job.saved_report_path,
                    Utc::now().to_rfc3339(),
                ],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "JOB_UPDATE_FAILED",
                    "Failed updating pipeline job state.",
                    err.to_string(),
                    "Check local storage.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn update_pipeline_stage(
        &self,
        stage: &PipelineStageRecord,
    ) -> Result<(), AppErrorPayload> {
        let guard = self.lock_conn("update_pipeline_stage")?;
        guard
            .execute(
                "UPDATE pipeline_job_stages
                 SET status = ?2,
                     started_at = ?3,
                     finished_at = ?4,
                     duration_ms = ?5,
                     exit_code = ?6,
                     progress_measurable = ?7,
                     progress_percent = ?8,
                     message = ?9,
                     failure_reason = ?10,
                     recovery_actions_json = ?11,
                     artifacts_json = ?12,
                     output_json = ?13,
                     raw_stdout = ?14,
                     stderr_excerpt = ?15
                 WHERE id = ?1",
                params![
                    stage.id,
                    stage.status.as_db_str(),
                    stage.started_at.map(|d| d.to_rfc3339()),
                    stage.finished_at.map(|d| d.to_rfc3339()),
                    stage.duration_ms as i64,
                    stage.exit_code,
                    if stage.progress_measurable { 1 } else { 0 },
                    stage.progress_percent.map(|p| p as i64),
                    stage.message,
                    stage.failure_reason,
                    serde_json::to_string(&stage.recovery_actions).unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&stage.generated_artifacts)
                        .unwrap_or_else(|_| "[]".into()),
                    stage
                        .output_json
                        .as_ref()
                        .and_then(|v| serde_json::to_string(v).ok()),
                    stage.raw_stdout,
                    stage.stderr_excerpt,
                ],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "STAGE_UPDATE_FAILED",
                    "Failed persisting pipeline stage update.",
                    err.to_string(),
                    "Check local storage.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn save_job_checkpoint(&self, cp: &JobCheckpointRecord) -> Result<(), AppErrorPayload> {
        let guard = self.lock_conn("save_job_checkpoint")?;
        guard
            .execute(
                "INSERT INTO pipeline_checkpoints (
                   checkpoint_id, job_id, label, stage_index,
                   completed_operation_ids_json, remaining_operation_ids_json,
                   target_path, target_sha256, resumable, notes, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    cp.checkpoint_id,
                    cp.job_id,
                    cp.label,
                    cp.stage_index as i64,
                    serde_json::to_string(&cp.completed_operation_ids)
                        .unwrap_or_else(|_| "[]".into()),
                    serde_json::to_string(&cp.remaining_operation_ids)
                        .unwrap_or_else(|_| "[]".into()),
                    cp.target_path,
                    cp.target_sha256,
                    if cp.resumable { 1 } else { 0 },
                    cp.notes,
                    cp.created_at.to_rfc3339(),
                ],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "CHECKPOINT_SAVE_FAILED",
                    "Failed persisting job checkpoint.",
                    err.to_string(),
                    "Check disk space.",
                    true,
                )
            })?;
        Ok(())
    }

    pub fn get_checkpoint(
        &self,
        checkpoint_id: &str,
    ) -> Result<Option<JobCheckpointRecord>, AppErrorPayload> {
        let guard = self.lock_conn("get_checkpoint")?;
        guard
            .query_row(
                "SELECT checkpoint_id, job_id, label, stage_index,
                        completed_operation_ids_json, remaining_operation_ids_json,
                        target_path, target_sha256, resumable, notes, created_at
                 FROM pipeline_checkpoints
                 WHERE checkpoint_id = ?1",
                params![checkpoint_id],
                Self::map_checkpoint_row,
            )
            .optional()
            .map_err(|err| {
                AppErrorPayload::new(
                    "CHECKPOINT_READ_FAILED",
                    "Could not read checkpoint record.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })
    }

    pub fn list_all_checkpoints(
        &self,
        limit: usize,
    ) -> Result<Vec<JobCheckpointRecord>, AppErrorPayload> {
        let guard = self.lock_conn("list_all_checkpoints")?;
        let mut stmt = guard
            .prepare(
                "SELECT checkpoint_id, job_id, label, stage_index,
                        completed_operation_ids_json, remaining_operation_ids_json,
                        target_path, target_sha256, resumable, notes, created_at
                 FROM pipeline_checkpoints
                 ORDER BY created_at DESC
                 LIMIT ?1",
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "CHECKPOINT_LIST_FAILED",
                    "Could not list job checkpoints.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        let rows = stmt
            .query_map(params![limit.min(100) as i64], Self::map_checkpoint_row)
            .map_err(|err| {
                AppErrorPayload::new(
                    "CHECKPOINT_ITER_FAILED",
                    "Failed reading checkpoint rows.",
                    err.to_string(),
                    "Retry operation.",
                    true,
                )
            })?;
        Ok(rows.flatten().collect())
    }

    pub fn list_checkpoints_for_job(
        &self,
        job_id: &str,
    ) -> Result<Vec<JobCheckpointRecord>, AppErrorPayload> {
        let guard = self.lock_conn("list_checkpoints_for_job")?;
        let mut stmt = guard
            .prepare(
                "SELECT checkpoint_id, job_id, label, stage_index,
                        completed_operation_ids_json, remaining_operation_ids_json,
                        target_path, target_sha256, resumable, notes, created_at
                 FROM pipeline_checkpoints
                 WHERE job_id = ?1
                 ORDER BY created_at DESC",
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "CHECKPOINT_JOB_QUERY_FAILED",
                    "Failed loading checkpoints for job.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;
        let rows = stmt
            .query_map(params![job_id], Self::map_checkpoint_row)
            .map_err(|err| {
                AppErrorPayload::new(
                    "CHECKPOINT_JOB_ITER_FAILED",
                    "Failed iterating checkpoints.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;
        Ok(rows.flatten().collect())
    }

    pub fn append_job_log(
        &self,
        job_id: &str,
        stage_index: Option<usize>,
        level: &str,
        category: &str,
        message: &str,
    ) -> Result<JobLogEntry, AppErrorPayload> {
        let now = Utc::now();
        let redacted = crate::logging::redact_sensitive(message);
        let guard = self.lock_conn("append_job_log")?;
        let next_seq: i64 = guard
            .query_row(
                "SELECT COALESCE(MAX(seq), 0) + 1 FROM pipeline_job_logs WHERE job_id = ?1",
                params![job_id],
                |r| r.get(0),
            )
            .unwrap_or(1);
        guard
            .execute(
                "INSERT INTO pipeline_job_logs (job_id, seq, stage_index, level, category, message, timestamp)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    job_id,
                    next_seq,
                    stage_index.map(|i| i as i64),
                    level,
                    category,
                    redacted,
                    now.to_rfc3339(),
                ],
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "JOB_LOG_WRITE_FAILED",
                    "Failed writing structured job log.",
                    err.to_string(),
                    "Check local storage.",
                    true,
                )
            })?;
        let id = guard.last_insert_rowid();
        Ok(JobLogEntry {
            id,
            job_id: job_id.to_string(),
            seq: next_seq.max(1) as u64,
            stage_index,
            level: level.to_string(),
            category: category.to_string(),
            message: redacted,
            timestamp: now,
        })
    }

    pub fn get_job_logs_page(
        &self,
        job_id: &str,
        offset: usize,
        limit: usize,
    ) -> Result<JobLogsPage, AppErrorPayload> {
        let clamped_limit = limit.clamp(1, 200);
        let guard = self.lock_conn("get_job_logs_page")?;
        let total_count: usize = guard
            .query_row(
                "SELECT COUNT(1) FROM pipeline_job_logs WHERE job_id = ?1",
                params![job_id],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
            .max(0) as usize;

        let mut stmt = guard
            .prepare(
                "SELECT id, job_id, seq, stage_index, level, category, message, timestamp
                 FROM pipeline_job_logs
                 WHERE job_id = ?1
                 ORDER BY seq ASC
                 LIMIT ?2 OFFSET ?3",
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "JOB_LOG_QUERY_FAILED",
                    "Failed querying structured job logs.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;

        let rows = stmt
            .query_map(params![job_id, clamped_limit as i64, offset as i64], |r| {
                let ts_str: String = r.get(7)?;
                let seq_i64: i64 = r.get(2)?;
                let stage_idx: Option<i64> = r.get(3)?;
                Ok(JobLogEntry {
                    id: r.get(0)?,
                    job_id: r.get(1)?,
                    seq: seq_i64.max(0) as u64,
                    stage_index: stage_idx.map(|v| v.max(0) as usize),
                    level: r.get(4)?,
                    category: r.get(5)?,
                    message: r.get(6)?,
                    timestamp: DateTime::parse_from_rfc3339(&ts_str)
                        .map(|d| d.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                })
            })
            .map_err(|err| {
                AppErrorPayload::new(
                    "JOB_LOG_ITER_FAILED",
                    "Failed iterating structured job logs.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;

        let entries: Vec<JobLogEntry> = rows.flatten().collect();
        let has_more = offset + entries.len() < total_count;
        Ok(JobLogsPage {
            job_id: job_id.to_string(),
            entries,
            total_count,
            offset,
            limit: clamped_limit,
            has_more,
        })
    }

    pub fn get_pipeline_job(
        &self,
        job_id: &str,
    ) -> Result<Option<PipelineJobRecord>, AppErrorPayload> {
        let base_opt = {
            let guard = self.lock_conn("get_pipeline_job")?;
            guard
                .query_row(
                    "SELECT job_id, correlation_id, dedup_key, title, project_id, project_name,
                            manifest_path, target_path, target_input_kind, mode, preset_name,
                            status, requires_approval, approved_at, started_at, finished_at,
                            duration_ms, completed_stages, total_stages, failure_reason,
                            recovery_hint, resumed_from_checkpoint_id, saved_report_path,
                            attach_to_manifest, created_at, updated_at
                     FROM pipeline_jobs
                     WHERE job_id = ?1",
                    params![job_id],
                    Self::map_pipeline_job_row,
                )
                .optional()
                .map_err(|err| {
                    AppErrorPayload::new(
                        "JOB_READ_FAILED",
                        "Failed loading pipeline job from SQLite.",
                        err.to_string(),
                        "Retry.",
                        true,
                    )
                })?
        };

        let Some(mut job) = base_opt else {
            return Ok(None);
        };
        job.stages = self.load_stages_for_job(&job.job_id)?;
        job.checkpoints = self.list_checkpoints_for_job(&job.job_id)?;
        let has_results = job.saved_report_path.is_some()
            || job
                .stages
                .iter()
                .any(|s| s.output_json.is_some() || s.status == JobStageState::Completed);
        job.controls = compute_job_controls(&job.status, &job.checkpoints, has_results);
        Ok(Some(job))
    }

    pub fn list_pipeline_jobs(
        &self,
        limit: usize,
    ) -> Result<Vec<PipelineJobRecord>, AppErrorPayload> {
        let job_ids: Vec<String> = {
            let guard = self.lock_conn("list_pipeline_jobs")?;
            let mut stmt = guard
                .prepare("SELECT job_id FROM pipeline_jobs ORDER BY created_at DESC LIMIT ?1")
                .map_err(|err| {
                    AppErrorPayload::new(
                        "JOB_LIST_FAILED",
                        "Could not list pipeline jobs.",
                        err.to_string(),
                        "Retry.",
                        true,
                    )
                })?;
            let rows = stmt
                .query_map(params![limit.min(100) as i64], |r| r.get::<_, String>(0))
                .map_err(|err| {
                    AppErrorPayload::new(
                        "JOB_LIST_ITER_FAILED",
                        "Failed iterating pipeline jobs.",
                        err.to_string(),
                        "Retry.",
                        true,
                    )
                })?;
            rows.flatten().collect()
        };

        let mut out = Vec::with_capacity(job_ids.len());
        for id in job_ids {
            if let Some(job) = self.get_pipeline_job(&id)? {
                out.push(job);
            }
        }
        Ok(out)
    }

    fn load_stages_for_job(
        &self,
        job_id: &str,
    ) -> Result<Vec<PipelineStageRecord>, AppErrorPayload> {
        let guard = self.lock_conn("load_stages_for_job")?;
        let mut stmt = guard
            .prepare(
                "SELECT id, job_id, stage_index, operation_id, stage_name, category, tool_in_use,
                        rea_subcommand, status, started_at, finished_at, duration_ms, exit_code,
                        progress_measurable, progress_percent, message, failure_reason,
                        recovery_actions_json, artifacts_json, output_json, raw_stdout, stderr_excerpt
                 FROM pipeline_job_stages
                 WHERE job_id = ?1
                 ORDER BY stage_index ASC",
            )
            .map_err(|err| {
                AppErrorPayload::new(
                    "STAGE_LIST_FAILED",
                    "Failed querying job stages.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;

        let rows = stmt
            .query_map(params![job_id], |r| {
                let stage_idx: i64 = r.get(2)?;
                let status_str: String = r.get(8)?;
                let started_str: Option<String> = r.get(9)?;
                let finished_str: Option<String> = r.get(10)?;
                let dur: i64 = r.get(11)?;
                let measurable: i64 = r.get(13)?;
                let pct: Option<i64> = r.get(14)?;
                let rec_json: String = r.get(17)?;
                let art_json: String = r.get(18)?;
                let out_json: Option<String> = r.get(19)?;

                Ok(PipelineStageRecord {
                    id: r.get(0)?,
                    job_id: r.get(1)?,
                    stage_index: stage_idx.max(0) as usize,
                    operation_id: r.get(3)?,
                    stage_name: r.get(4)?,
                    category: r.get(5)?,
                    tool_in_use: r.get(6)?,
                    rea_subcommand: r.get(7)?,
                    status: JobStageState::from_db_str(&status_str),
                    started_at: parse_opt_dt(started_str),
                    finished_at: parse_opt_dt(finished_str),
                    duration_ms: dur.max(0) as u64,
                    exit_code: r.get(12)?,
                    progress_measurable: measurable != 0,
                    progress_percent: pct.map(|v| v.clamp(0, 100) as u8),
                    message: r.get(15)?,
                    failure_reason: r.get(16)?,
                    recovery_actions: serde_json::from_str(&rec_json).unwrap_or_default(),
                    generated_artifacts: serde_json::from_str(&art_json).unwrap_or_default(),
                    output_json: out_json.and_then(|s| serde_json::from_str(&s).ok()),
                    raw_stdout: r.get(20)?,
                    stderr_excerpt: r.get(21)?,
                })
            })
            .map_err(|err| {
                AppErrorPayload::new(
                    "STAGE_ITER_FAILED",
                    "Failed iterating job stages.",
                    err.to_string(),
                    "Retry.",
                    true,
                )
            })?;

        Ok(rows.flatten().collect())
    }

    fn map_pipeline_job_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<PipelineJobRecord> {
        let mode_str: String = r.get(9)?;
        let status_str: String = r.get(11)?;
        let req_app: i64 = r.get(12)?;
        let dur: i64 = r.get(16)?;
        let comp: i64 = r.get(17)?;
        let total: i64 = r.get(18)?;
        let attach: i64 = r.get(23)?;
        let created_str: String = r.get(24)?;
        let updated_str: String = r.get(25)?;
        let status = JobStageState::from_db_str(&status_str);

        Ok(PipelineJobRecord {
            job_id: r.get(0)?,
            correlation_id: r.get(1)?,
            dedup_key: r.get(2)?,
            title: r.get(3)?,
            project_id: r.get(4)?,
            project_name: r.get(5)?,
            manifest_path: r.get(6)?,
            target_path: r.get(7)?,
            target_input_kind: r.get(8)?,
            mode: serde_json::from_str::<OperationSelectionMode>(&format!("\"{mode_str}\""))
                .unwrap_or(OperationSelectionMode::Recommended),
            preset_name: r.get(10)?,
            controls: compute_job_controls(&status, &[], false),
            status,
            requires_approval: req_app != 0,
            approved_at: parse_opt_dt(r.get(13)?),
            started_at: parse_opt_dt(r.get(14)?),
            finished_at: parse_opt_dt(r.get(15)?),
            duration_ms: dur.max(0) as u64,
            completed_stages: comp.max(0) as usize,
            total_stages: total.max(0) as usize,
            failure_reason: r.get(19)?,
            recovery_hint: r.get(20)?,
            resumed_from_checkpoint_id: r.get(21)?,
            saved_report_path: r.get(22)?,
            attach_to_manifest: attach != 0,
            created_at: parse_dt(&created_str),
            updated_at: parse_dt(&updated_str),
            stages: Vec::new(),
            checkpoints: Vec::new(),
        })
    }

    fn map_checkpoint_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<JobCheckpointRecord> {
        let stage_idx: i64 = r.get(3)?;
        let comp_json: String = r.get(4)?;
        let rem_json: String = r.get(5)?;
        let res_i64: i64 = r.get(8)?;
        let created_str: String = r.get(10)?;
        Ok(JobCheckpointRecord {
            checkpoint_id: r.get(0)?,
            job_id: r.get(1)?,
            label: r.get(2)?,
            stage_index: stage_idx.max(0) as usize,
            completed_operation_ids: serde_json::from_str(&comp_json).unwrap_or_default(),
            remaining_operation_ids: serde_json::from_str(&rem_json).unwrap_or_default(),
            target_path: r.get(6)?,
            target_sha256: r.get(7)?,
            resumable: res_i64 != 0,
            notes: r.get(9)?,
            created_at: parse_dt(&created_str),
        })
    }
}

fn parse_dt(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

fn parse_opt_dt(s: Option<String>) -> Option<DateTime<Utc>> {
    s.as_deref()
        .and_then(|v| DateTime::parse_from_rfc3339(v).ok())
        .map(|d| d.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn startup_recovery_detects_interrupted_jobs_and_creates_resumable_checkpoint() {
        let dir = tempdir().unwrap();
        let db = Database::open(&dir.path().join("phase5_recovery.db")).unwrap();

        let now = Utc::now();
        let job = PipelineJobRecord {
            job_id: "JOB-CRASH01".into(),
            correlation_id: "AB-JOB-CRASH01".into(),
            dedup_key: "p1|sample.dll|rea_controller_validate_path,rea_classify".into(),
            title: "Sample DLL Inspection".into(),
            project_id: Some("p1".into()),
            project_name: Some("Sample".into()),
            manifest_path: None,
            target_path: Some(r"D:\REA-Sandbox\Input\original.dll".into()),
            target_input_kind: Some("library_dll".into()),
            mode: OperationSelectionMode::Recommended,
            preset_name: None,
            status: JobStageState::Running,
            requires_approval: false,
            approved_at: Some(now),
            started_at: Some(now),
            finished_at: None,
            duration_ms: 120,
            completed_stages: 1,
            total_stages: 2,
            failure_reason: None,
            recovery_hint: None,
            resumed_from_checkpoint_id: None,
            saved_report_path: None,
            attach_to_manifest: false,
            created_at: now,
            updated_at: now,
            stages: vec![
                PipelineStageRecord {
                    id: "STG-1".into(),
                    job_id: "JOB-CRASH01".into(),
                    stage_index: 0,
                    operation_id: "rea_controller_validate_path".into(),
                    stage_name: "Controller Path Policy Validation".into(),
                    category: "File Information".into(),
                    tool_in_use: "REA Controller".into(),
                    rea_subcommand: "controller.py validate-path".into(),
                    status: JobStageState::Completed,
                    started_at: Some(now),
                    finished_at: Some(now),
                    duration_ms: 120,
                    exit_code: Some(0),
                    progress_measurable: true,
                    progress_percent: Some(100),
                    message: "Accepted".into(),
                    failure_reason: None,
                    recovery_actions: vec![],
                    generated_artifacts: vec!["Path Policy Decision JSON".into()],
                    output_json: Some(serde_json::json!({"valid": true})),
                    raw_stdout: None,
                    stderr_excerpt: None,
                },
                PipelineStageRecord {
                    id: "STG-2".into(),
                    job_id: "JOB-CRASH01".into(),
                    stage_index: 1,
                    operation_id: "rea_classify".into(),
                    stage_name: "PE Binary Classification".into(),
                    category: "File Information".into(),
                    tool_in_use: "REA Autopilot V2".into(),
                    rea_subcommand: "rea_autopilot.py classify".into(),
                    status: JobStageState::Running,
                    started_at: Some(now),
                    finished_at: None,
                    duration_ms: 0,
                    exit_code: None,
                    progress_measurable: false,
                    progress_percent: None,
                    message: "Running...".into(),
                    failure_reason: None,
                    recovery_actions: vec![],
                    generated_artifacts: vec![],
                    output_json: None,
                    raw_stdout: None,
                    stderr_excerpt: None,
                },
            ],
            checkpoints: vec![],
            controls: compute_job_controls(&JobStageState::Running, &[], false),
        };

        db.insert_pipeline_job(&job).unwrap();
        assert_eq!(
            db.has_active_pipeline_job_for_dedup(&job.dedup_key)
                .unwrap()
                .as_deref(),
            Some("JOB-CRASH01")
        );

        // Simulate restart -> recovery sweep must transition running job to interrupted & write checkpoint
        let recovered = db.recover_interrupted_jobs_on_startup().unwrap();
        assert_eq!(recovered, vec!["JOB-CRASH01".to_string()]);

        let loaded = db.get_pipeline_job("JOB-CRASH01").unwrap().unwrap();
        assert_eq!(loaded.status, JobStageState::Interrupted);
        assert_eq!(loaded.stages[0].status, JobStageState::Completed);
        assert_eq!(loaded.stages[1].status, JobStageState::Interrupted);
        assert_eq!(loaded.checkpoints.len(), 1);
        assert_eq!(
            loaded.checkpoints[0].completed_operation_ids,
            vec!["rea_controller_validate_path".to_string()]
        );
        assert_eq!(
            loaded.checkpoints[0].remaining_operation_ids,
            vec!["rea_classify".to_string()]
        );
        assert!(loaded.controls.can_resume_checkpoint);
        assert!(!loaded.controls.can_pause);

        // Paginated job logs
        db.append_job_log("JOB-CRASH01", Some(0), "info", "stage", "Stage 0 done")
            .unwrap();
        db.append_job_log("JOB-CRASH01", Some(1), "error", "stage", "Crash test")
            .unwrap();
        let page1 = db.get_job_logs_page("JOB-CRASH01", 0, 2).unwrap();
        assert_eq!(page1.total_count, 3); // 1 recovery log + 2 appended
        assert_eq!(page1.entries.len(), 2);
        assert!(page1.has_more);
        let page2 = db.get_job_logs_page("JOB-CRASH01", 2, 2).unwrap();
        assert_eq!(page2.entries.len(), 1);
        assert!(!page2.has_more);
    }
}

-- Antibits Schema Migration 0004: Phase 5 Job Management
-- Persists multi-stage visual pipeline jobs, per-stage execution state,
-- bounded structured job logs, and resumable stage checkpoints for
-- failure recovery and unexpected-shutdown detection.

CREATE TABLE IF NOT EXISTS pipeline_jobs (
    job_id TEXT PRIMARY KEY,
    correlation_id TEXT NOT NULL,
    dedup_key TEXT NOT NULL,
    title TEXT NOT NULL,
    project_id TEXT,
    project_name TEXT,
    manifest_path TEXT,
    target_path TEXT,
    target_input_kind TEXT,
    mode TEXT NOT NULL,
    preset_name TEXT,
    status TEXT NOT NULL,
    requires_approval INTEGER NOT NULL DEFAULT 0,
    approved_at TEXT,
    started_at TEXT,
    finished_at TEXT,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    completed_stages INTEGER NOT NULL DEFAULT 0,
    total_stages INTEGER NOT NULL DEFAULT 0,
    failure_reason TEXT,
    recovery_hint TEXT,
    resumed_from_checkpoint_id TEXT,
    saved_report_path TEXT,
    attach_to_manifest INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_pipeline_jobs_created_at ON pipeline_jobs (created_at DESC);
CREATE INDEX IF NOT EXISTS idx_pipeline_jobs_status ON pipeline_jobs (status);

CREATE TABLE IF NOT EXISTS pipeline_job_stages (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL,
    stage_index INTEGER NOT NULL,
    operation_id TEXT NOT NULL,
    stage_name TEXT NOT NULL,
    category TEXT NOT NULL,
    tool_in_use TEXT NOT NULL,
    rea_subcommand TEXT NOT NULL,
    status TEXT NOT NULL,
    started_at TEXT,
    finished_at TEXT,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    exit_code INTEGER,
    progress_measurable INTEGER NOT NULL DEFAULT 0,
    progress_percent INTEGER,
    message TEXT NOT NULL DEFAULT '',
    failure_reason TEXT,
    recovery_actions_json TEXT NOT NULL DEFAULT '[]',
    artifacts_json TEXT NOT NULL DEFAULT '[]',
    output_json TEXT,
    raw_stdout TEXT,
    stderr_excerpt TEXT,
    FOREIGN KEY (job_id) REFERENCES pipeline_jobs(job_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_pipeline_job_stages_job_idx
    ON pipeline_job_stages (job_id, stage_index ASC);

CREATE TABLE IF NOT EXISTS pipeline_job_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    stage_index INTEGER,
    level TEXT NOT NULL,
    category TEXT NOT NULL,
    message TEXT NOT NULL,
    timestamp TEXT NOT NULL,
    FOREIGN KEY (job_id) REFERENCES pipeline_jobs(job_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_pipeline_job_logs_job_seq
    ON pipeline_job_logs (job_id, seq ASC);

CREATE TABLE IF NOT EXISTS pipeline_checkpoints (
    checkpoint_id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL,
    label TEXT NOT NULL,
    stage_index INTEGER NOT NULL,
    completed_operation_ids_json TEXT NOT NULL,
    remaining_operation_ids_json TEXT NOT NULL,
    target_path TEXT,
    target_sha256 TEXT,
    resumable INTEGER NOT NULL DEFAULT 1,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    FOREIGN KEY (job_id) REFERENCES pipeline_jobs(job_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_pipeline_checkpoints_job
    ON pipeline_checkpoints (job_id, created_at DESC);

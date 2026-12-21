-- Antibits Phase 7 Migration: Dependency Management, Trusted Acquisition Audit, and Repair Workflows

CREATE TABLE IF NOT EXISTS dependency_runs (
    run_id TEXT PRIMARY KEY,
    operation_kind TEXT NOT NULL,
    setup_mode TEXT,
    status TEXT NOT NULL,
    requested_tool_ids_json TEXT NOT NULL DEFAULT '[]',
    total_download_bytes INTEGER NOT NULL DEFAULT 0,
    total_install_bytes INTEGER NOT NULL DEFAULT 0,
    available_disk_bytes INTEGER NOT NULL DEFAULT 0,
    elevation_required INTEGER NOT NULL DEFAULT 0,
    completed_count INTEGER NOT NULL DEFAULT 0,
    failed_count INTEGER NOT NULL DEFAULT 0,
    skipped_count INTEGER NOT NULL DEFAULT 0,
    summary_message TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    completed_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_dependency_runs_updated
    ON dependency_runs (updated_at DESC);

CREATE TABLE IF NOT EXISTS dependency_run_items (
    item_id TEXT PRIMARY KEY,
    run_id TEXT NOT NULL,
    step_index INTEGER NOT NULL,
    tool_id TEXT NOT NULL,
    display_name TEXT NOT NULL,
    action_type TEXT NOT NULL,
    status TEXT NOT NULL,
    source_provider TEXT NOT NULL,
    package_id TEXT,
    official_url TEXT,
    expected_sha256 TEXT,
    integrity_status TEXT NOT NULL DEFAULT 'pending',
    elevation_required INTEGER NOT NULL DEFAULT 0,
    elevation_reason TEXT,
    download_bytes INTEGER NOT NULL DEFAULT 0,
    install_bytes INTEGER NOT NULL DEFAULT 0,
    started_at TEXT,
    finished_at TEXT,
    duration_ms INTEGER,
    message TEXT NOT NULL,
    failure_reason TEXT,
    recovery_action TEXT,
    rollback_performed INTEGER NOT NULL DEFAULT 0,
    output_excerpt TEXT,
    FOREIGN KEY (run_id) REFERENCES dependency_runs(run_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_dependency_run_items_run
    ON dependency_run_items (run_id, step_index ASC);

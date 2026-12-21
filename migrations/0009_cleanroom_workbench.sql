-- Migration 0009: Clean-Room & Behavioral Trace Workbench (Registry Footprints, Sandbox Traces, Clean-Room Workspaces)

CREATE TABLE IF NOT EXISTS registry_footprint_snapshots (
    snapshot_id TEXT PRIMARY KEY,
    label TEXT NOT NULL,
    app_count INTEGER NOT NULL,
    sha256 TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sandbox_trace_sessions (
    session_id TEXT PRIMARY KEY,
    target_path TEXT NOT NULL,
    target_file_name TEXT NOT NULL,
    wsb_path TEXT NOT NULL,
    output_dir TEXT NOT NULL,
    status TEXT NOT NULL,
    summary_json TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cleanroom_workspaces (
    workspace_id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    original_target_path TEXT NOT NULL,
    original_sha256 TEXT NOT NULL,
    workspace_dir TEXT NOT NULL,
    language TEXT NOT NULL,
    spec_json TEXT NOT NULL,
    last_build_json TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO schema_migrations (version, name, applied_at)
VALUES (9, '0009_cleanroom_workbench', datetime('now'));

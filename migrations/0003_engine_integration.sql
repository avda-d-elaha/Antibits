-- Antibits Schema Migration 0003: Phase 4 Engine Integration
-- Stores cached engine health/capabilities (for offline inspection),
-- user-saved operation presets (Section 12 Preset mode),
-- and persisted read-only engine execution run history.

CREATE TABLE IF NOT EXISTS engine_cache (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    health_json TEXT NOT NULL,
    capabilities_json TEXT NOT NULL,
    captured_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS operation_presets (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    operation_ids_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS engine_runs (
    run_id TEXT PRIMARY KEY,
    correlation_id TEXT NOT NULL,
    dedup_key TEXT NOT NULL,
    project_id TEXT,
    project_name TEXT,
    target_path TEXT,
    mode TEXT NOT NULL,
    preset_name TEXT,
    status TEXT NOT NULL,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    steps_json TEXT NOT NULL,
    summary TEXT NOT NULL,
    error_message TEXT
);

CREATE INDEX IF NOT EXISTS idx_engine_runs_started_at ON engine_runs (started_at DESC);
CREATE INDEX IF NOT EXISTS idx_engine_runs_project_id ON engine_runs (project_id);

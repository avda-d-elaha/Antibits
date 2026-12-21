-- Antibits Phase 2 Migration: Environment Discovery, Tool Registry Cache, and Onboarding State

CREATE TABLE IF NOT EXISTS onboarding_state (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    completed INTEGER NOT NULL DEFAULT 0,
    setup_mode TEXT,
    selected_component_ids_json TEXT NOT NULL DEFAULT '[]',
    completed_at TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS environment_snapshots (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    snapshot_json TEXT NOT NULL,
    captured_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tool_registry_cache (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    tools_json TEXT NOT NULL,
    capabilities_json TEXT NOT NULL,
    captured_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tool_user_overrides (
    tool_id TEXT PRIMARY KEY,
    custom_path TEXT,
    notes TEXT,
    updated_at TEXT NOT NULL
);

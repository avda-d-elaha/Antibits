-- Migration 0008: Persistent verified tool integration bindings for One-Click Fix & Integration Sync

CREATE TABLE IF NOT EXISTS tool_verified_integrations (
    tool_id TEXT PRIMARY KEY,
    status TEXT NOT NULL,
    note TEXT NOT NULL,
    verified_at TEXT NOT NULL
);

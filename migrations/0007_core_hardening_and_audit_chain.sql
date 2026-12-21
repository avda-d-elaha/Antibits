-- Antibits Phase 8.5 Migration: Tamper-Evident SHA-256 Audit Chain & DPAPI Protected Secrets Store

CREATE TABLE IF NOT EXISTS audit_hash_chain (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id TEXT NOT NULL UNIQUE,
    category TEXT NOT NULL,
    action TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    prev_hash TEXT NOT NULL,
    entry_hash TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_hash_chain_created
    ON audit_hash_chain (created_at DESC);

CREATE TABLE IF NOT EXISTS protected_secrets (
    secret_key TEXT PRIMARY KEY,
    dpapi_blob BLOB NOT NULL,
    description TEXT,
    updated_at TEXT NOT NULL
);

-- Antibits Schema Migration 0005: Phase 6 Local AI Assistant
-- Stores local-only AI conversations, messages with real token/duration metadata,
-- and validated action proposals requiring explicit user review.

CREATE TABLE IF NOT EXISTS ai_conversations (
    conversation_id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    project_id TEXT,
    project_name TEXT,
    model_name TEXT,
    context_scope TEXT NOT NULL DEFAULT 'project',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ai_conversations_updated
    ON ai_conversations (updated_at DESC);

CREATE TABLE IF NOT EXISTS ai_messages (
    message_id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    model_name TEXT,
    attachments_json TEXT NOT NULL DEFAULT '[]',
    prompt_tokens INTEGER,
    eval_tokens INTEGER,
    total_duration_ms INTEGER,
    cancelled INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    FOREIGN KEY (conversation_id) REFERENCES ai_conversations(conversation_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_ai_messages_conv_created
    ON ai_messages (conversation_id, created_at ASC);

CREATE TABLE IF NOT EXISTS ai_action_proposals (
    proposal_id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL,
    message_id TEXT NOT NULL,
    action_type TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    operation_ids_json TEXT NOT NULL DEFAULT '[]',
    target_path TEXT,
    artifact_id TEXT,
    status TEXT NOT NULL DEFAULT 'pending',
    result_note TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (conversation_id) REFERENCES ai_conversations(conversation_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_ai_proposals_conv
    ON ai_action_proposals (conversation_id, created_at ASC);

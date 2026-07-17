-- 0004_sync.sql
-- Phiên chạy đồng bộ, các action và recovery journal (theo 04-Data-Model §9-12, 06-Sync, 07-Safety).

CREATE TABLE IF NOT EXISTS sync_sessions (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    plan_id TEXT NOT NULL,
    status TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    processed_items INTEGER NOT NULL DEFAULT 0,
    success_items INTEGER NOT NULL DEFAULT 0,
    failed_items INTEGER NOT NULL DEFAULT 0,
    skipped_items INTEGER NOT NULL DEFAULT 0,
    processed_bytes INTEGER NOT NULL DEFAULT 0,
    error_summary TEXT,
    app_version TEXT NOT NULL,
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id),
    FOREIGN KEY(plan_id) REFERENCES sync_plans(id)
);

CREATE INDEX IF NOT EXISTS idx_sync_sessions_profile
    ON sync_sessions(profile_id, started_at DESC);

CREATE TABLE IF NOT EXISTS sync_actions (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    plan_item_id TEXT NOT NULL,
    sequence_no INTEGER NOT NULL,
    status TEXT NOT NULL,
    started_at INTEGER,
    finished_at INTEGER,
    source_path TEXT,
    destination_path TEXT,
    temp_path TEXT,
    backup_path TEXT,
    bytes_copied INTEGER NOT NULL DEFAULT 0,
    source_hash TEXT,
    destination_hash TEXT,
    error_code TEXT,
    error_message TEXT,
    retry_count INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY(session_id) REFERENCES sync_sessions(id) ON DELETE CASCADE,
    FOREIGN KEY(plan_item_id) REFERENCES sync_plan_items(id)
);

CREATE INDEX IF NOT EXISTS idx_sync_actions_session
    ON sync_actions(session_id, sequence_no);

CREATE TABLE IF NOT EXISTS recovery_journal (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    action_id TEXT NOT NULL,
    phase TEXT NOT NULL,
    original_path TEXT,
    temp_path TEXT,
    backup_path TEXT,
    committed INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(session_id) REFERENCES sync_sessions(id) ON DELETE CASCADE,
    FOREIGN KEY(action_id) REFERENCES sync_actions(id) ON DELETE CASCADE
);

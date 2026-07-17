-- 0003_plans.sql
-- Bảng kế hoạch đồng bộ và các mục plan (theo 04-Data-Model §7-8, 06-Sync §2).

CREATE TABLE IF NOT EXISTS sync_plans (
    id TEXT PRIMARY KEY,
    scan_id TEXT NOT NULL,
    profile_id TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    source_revision TEXT,
    selected_count INTEGER NOT NULL DEFAULT 0,
    total_copy_bytes INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY(scan_id) REFERENCES scan_sessions(id),
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id)
);

CREATE INDEX IF NOT EXISTS idx_sync_plans_profile
    ON sync_plans(profile_id, created_at DESC);

CREATE TABLE IF NOT EXISTS sync_plan_items (
    id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    comparison_key TEXT NOT NULL,
    action TEXT NOT NULL,
    reason TEXT NOT NULL,
    source_side TEXT,
    destination_side TEXT,
    source_size INTEGER,
    destination_size INTEGER,
    source_modified_ns INTEGER,
    destination_modified_ns INTEGER,
    source_hash TEXT,
    destination_hash TEXT,
    selected INTEGER NOT NULL DEFAULT 1,
    risk_level TEXT NOT NULL DEFAULT 'normal',
    sequence_no INTEGER NOT NULL,
    FOREIGN KEY(plan_id) REFERENCES sync_plans(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_plan_items_plan_action
    ON sync_plan_items(plan_id, action);

CREATE INDEX IF NOT EXISTS idx_plan_items_plan_selected
    ON sync_plan_items(plan_id, selected);

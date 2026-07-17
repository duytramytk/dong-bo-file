-- 0001_profiles.sql
-- Tạo bảng profile và quy tắc loại trừ (theo 04-Data-Model §3-4).

CREATE TABLE IF NOT EXISTS sync_profiles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    folder_a TEXT NOT NULL,
    folder_b TEXT NOT NULL,
    sync_mode TEXT NOT NULL,
    conflict_policy TEXT NOT NULL,
    delete_policy TEXT NOT NULL,
    verify_policy TEXT NOT NULL,
    follow_symlinks INTEGER NOT NULL DEFAULT 0,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    last_success_at INTEGER,
    UNIQUE(name)
);

CREATE TABLE IF NOT EXISTS exclude_rules (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    pattern TEXT NOT NULL,
    rule_order INTEGER NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_exclude_rules_profile
    ON exclude_rules(profile_id, rule_order);

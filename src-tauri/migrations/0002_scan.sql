-- 0002_scan.sql
-- Bảng phiên quét và các entry đã quét (theo 04-Data-Model §5-6, 05-Scanning §2).

CREATE TABLE IF NOT EXISTS scan_sessions (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    status TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    files_a INTEGER NOT NULL DEFAULT 0,
    files_b INTEGER NOT NULL DEFAULT 0,
    bytes_a INTEGER NOT NULL DEFAULT 0,
    bytes_b INTEGER NOT NULL DEFAULT 0,
    warning_count INTEGER NOT NULL DEFAULT 0,
    error_count INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id)
);

CREATE INDEX IF NOT EXISTS idx_scan_sessions_profile
    ON scan_sessions(profile_id, started_at DESC);

CREATE TABLE IF NOT EXISTS scan_entries (
    scan_id TEXT NOT NULL,
    side TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    comparison_key TEXT NOT NULL,
    absolute_path TEXT NOT NULL,
    entry_type TEXT NOT NULL,
    size_bytes INTEGER,
    modified_ns INTEGER,
    created_ns INTEGER,
    hash_blake3 TEXT,
    readable INTEGER NOT NULL DEFAULT 1,
    error_code TEXT,
    PRIMARY KEY(scan_id, side, comparison_key),
    FOREIGN KEY(scan_id) REFERENCES scan_sessions(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_scan_entries_path
    ON scan_entries(scan_id, comparison_key);

CREATE INDEX IF NOT EXISTS idx_scan_entries_side
    ON scan_entries(scan_id, side);

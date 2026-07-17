-- 0005_snapshots.sql
-- Snapshot baseline cho đồng bộ hai chiều (06-Sync §8, GĐ8).
-- Lưu trạng thái đã đồng bộ thành công gần nhất của mỗi phía theo comparison_key
-- để phát hiện bên nào đã thay đổi / bị xóa ở lần chạy kế tiếp.

CREATE TABLE IF NOT EXISTS sync_snapshots (
    profile_id TEXT NOT NULL,
    comparison_key TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    a_exists INTEGER NOT NULL DEFAULT 0,
    a_size INTEGER,
    a_modified_ns INTEGER,
    a_hash TEXT,
    b_exists INTEGER NOT NULL DEFAULT 0,
    b_size INTEGER,
    b_modified_ns INTEGER,
    b_hash TEXT,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (profile_id, comparison_key),
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_snapshots_profile
    ON sync_snapshots(profile_id);

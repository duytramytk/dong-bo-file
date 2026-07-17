-- 0008_schedules.sql
-- Lịch tự động đồng bộ theo chu kỳ cho mỗi profile (GĐ9 Automation).
-- Scheduler nội bộ chỉ hoạt động khi app đang chạy (09-Windows §13).

CREATE TABLE IF NOT EXISTS sync_schedules (
    profile_id TEXT PRIMARY KEY,
    enabled INTEGER NOT NULL DEFAULT 0,
    interval_minutes INTEGER NOT NULL DEFAULT 60,
    run_on_startup INTEGER NOT NULL DEFAULT 0,
    last_run_at INTEGER,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id) ON DELETE CASCADE
);

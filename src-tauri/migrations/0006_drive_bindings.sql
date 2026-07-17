-- 0006_drive_bindings.sql
-- Ràng buộc ổ đĩa cho mỗi phía của profile (04-Data-Model §13, 09-Windows §11).
-- Lưu volume serial/label để nhận diện USB dù ký tự ổ đĩa thay đổi (E: -> F:).

CREATE TABLE IF NOT EXISTS drive_bindings (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    side TEXT NOT NULL,
    volume_serial TEXT,
    volume_label TEXT,
    filesystem TEXT,
    expected_root TEXT,
    last_drive_letter TEXT,
    auto_prompt INTEGER NOT NULL DEFAULT 1,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_drive_bindings_profile
    ON drive_bindings(profile_id);

CREATE INDEX IF NOT EXISTS idx_drive_bindings_serial
    ON drive_bindings(volume_serial);

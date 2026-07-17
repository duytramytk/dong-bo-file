-- 0007_settings.sql
-- Cấu hình ứng dụng dạng key/value (03-Technical-Architecture, GĐ9).
-- Lưu các tùy chọn tự động hóa: chạy cùng Windows, thu nhỏ xuống tray, thông báo…

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

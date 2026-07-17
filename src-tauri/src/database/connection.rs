use crate::domain::error::AppError;
use rusqlite::Connection;
use std::path::Path;

/// Mở kết nối SQLite và áp dụng cấu hình an toàn (04-Data-Model §2).
pub fn open_database(path: &Path) -> Result<Connection, AppError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(AppError::Io)?;
    }
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")
        .map_err(AppError::Database)?;
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(AppError::Database)?;
    conn.pragma_update(None, "synchronous", "NORMAL")
        .map_err(AppError::Database)?;
    conn.pragma_update(None, "busy_timeout", 5000)
        .map_err(AppError::Database)?;
    Ok(conn)
}

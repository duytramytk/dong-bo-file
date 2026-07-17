//! Cấu hình ứng dụng dạng key/value (GĐ9). Giá trị lưu dưới dạng chuỗi; tầng
//! trên tự diễn giải (bool/number/JSON). Đơn giản, dễ migrate.

use crate::database::migrations::now_ms;
use crate::domain::error::AppError;
use rusqlite::Connection;
use std::collections::HashMap;

/// Đọc một giá trị theo key. None nếu chưa được đặt.
pub fn get(conn: &Connection, key: &str) -> Result<Option<String>, AppError> {
    let v = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            [key],
            |row| row.get::<_, String>(0),
        )
        .ok();
    Ok(v)
}

/// Đặt (thêm mới hoặc cập nhật) một giá trị.
pub fn set(conn: &Connection, key: &str, value: &str) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO app_settings (key, value, updated_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        rusqlite::params![key, value, now_ms()],
    )?;
    Ok(())
}

/// Đọc toàn bộ cấu hình thành map.
pub fn get_all(conn: &Connection) -> Result<HashMap<String, String>, AppError> {
    let mut stmt = conn.prepare("SELECT key, value FROM app_settings")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut map = HashMap::new();
    for r in rows {
        let (k, v) = r?;
        map.insert(k, v);
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations::run_migrations;

    fn mem() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        run_migrations(&mut conn).unwrap();
        conn
    }

    #[test]
    fn set_get_roundtrip() {
        let conn = mem();
        assert_eq!(get(&conn, "run_on_startup").unwrap(), None);
        set(&conn, "run_on_startup", "true").unwrap();
        assert_eq!(
            get(&conn, "run_on_startup").unwrap().as_deref(),
            Some("true")
        );
    }

    #[test]
    fn set_updates_existing() {
        let conn = mem();
        set(&conn, "lang", "vi").unwrap();
        set(&conn, "lang", "en").unwrap();
        assert_eq!(get(&conn, "lang").unwrap().as_deref(), Some("en"));
        assert_eq!(get_all(&conn).unwrap().len(), 1);
    }

    #[test]
    fn get_all_returns_map() {
        let conn = mem();
        set(&conn, "a", "1").unwrap();
        set(&conn, "b", "2").unwrap();
        let all = get_all(&conn).unwrap();
        assert_eq!(all.get("a").map(String::as_str), Some("1"));
        assert_eq!(all.get("b").map(String::as_str), Some("2"));
    }
}

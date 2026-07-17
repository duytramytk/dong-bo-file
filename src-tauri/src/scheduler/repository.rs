//! Bền hóa lịch tự động đồng bộ (GĐ9). Một bản ghi cho mỗi profile.

use crate::database::migrations::now_ms;
use crate::domain::error::AppError;
use crate::scheduler::Schedule;
use rusqlite::Connection;

/// Đọc lịch của một profile. None nếu chưa cấu hình.
pub fn get(conn: &Connection, profile_id: &str) -> Result<Option<Schedule>, AppError> {
    let s = conn
        .query_row(
            "SELECT profile_id, enabled, interval_minutes, run_on_startup, last_run_at
             FROM sync_schedules WHERE profile_id = ?1",
            [profile_id],
            row_to_schedule,
        )
        .ok();
    Ok(s)
}

/// Thêm mới hoặc cập nhật lịch (giữ nguyên last_run_at nếu không truyền).
pub fn upsert(conn: &Connection, s: &Schedule) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO sync_schedules
            (profile_id, enabled, interval_minutes, run_on_startup, last_run_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(profile_id) DO UPDATE SET
            enabled = excluded.enabled,
            interval_minutes = excluded.interval_minutes,
            run_on_startup = excluded.run_on_startup,
            last_run_at = excluded.last_run_at,
            updated_at = excluded.updated_at",
        rusqlite::params![
            s.profile_id,
            s.enabled as i64,
            s.interval_minutes.max(1),
            s.run_on_startup as i64,
            s.last_run_at,
            now_ms(),
        ],
    )?;
    Ok(())
}

/// Liệt kê tất cả lịch đang bật (để scheduler tick kiểm tra đến hạn).
pub fn list_enabled(conn: &Connection) -> Result<Vec<Schedule>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT profile_id, enabled, interval_minutes, run_on_startup, last_run_at
         FROM sync_schedules WHERE enabled = 1",
    )?;
    let rows = stmt.query_map([], row_to_schedule)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Cập nhật mốc chạy gần nhất khi một lần chạy được kích hoạt.
pub fn mark_run(conn: &Connection, profile_id: &str, at_ms: i64) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_schedules SET last_run_at = ?2, updated_at = ?3 WHERE profile_id = ?1",
        rusqlite::params![profile_id, at_ms, now_ms()],
    )?;
    Ok(())
}

fn row_to_schedule(row: &rusqlite::Row<'_>) -> rusqlite::Result<Schedule> {
    let enabled: i64 = row.get(1)?;
    let run_on_startup: i64 = row.get(3)?;
    Ok(Schedule {
        profile_id: row.get(0)?,
        enabled: enabled != 0,
        interval_minutes: row.get(2)?,
        run_on_startup: run_on_startup != 0,
        last_run_at: row.get(4)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::migrations::run_migrations;

    fn mem() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        run_migrations(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO sync_profiles (id, name, folder_a, folder_b, sync_mode,
                 conflict_policy, delete_policy, verify_policy, created_at, updated_at)
             VALUES ('p1','n','a','b','two_way','newer','backup','size',0,0)",
            [],
        )
        .unwrap();
        conn
    }

    fn sched() -> Schedule {
        Schedule {
            profile_id: "p1".into(),
            enabled: true,
            interval_minutes: 30,
            run_on_startup: true,
            last_run_at: None,
        }
    }

    #[test]
    fn upsert_get_roundtrip() {
        let conn = mem();
        assert!(get(&conn, "p1").unwrap().is_none());
        upsert(&conn, &sched()).unwrap();
        let got = get(&conn, "p1").unwrap().unwrap();
        assert_eq!(got.interval_minutes, 30);
        assert!(got.enabled);
        assert!(got.run_on_startup);
    }

    #[test]
    fn upsert_updates_existing() {
        let conn = mem();
        upsert(&conn, &sched()).unwrap();
        let mut s = sched();
        s.interval_minutes = 5;
        s.enabled = false;
        upsert(&conn, &s).unwrap();
        let got = get(&conn, "p1").unwrap().unwrap();
        assert_eq!(got.interval_minutes, 5);
        assert!(!got.enabled);
    }

    #[test]
    fn list_enabled_excludes_disabled() {
        let conn = mem();
        let mut s = sched();
        s.enabled = false;
        upsert(&conn, &s).unwrap();
        assert!(list_enabled(&conn).unwrap().is_empty());
        s.enabled = true;
        upsert(&conn, &s).unwrap();
        assert_eq!(list_enabled(&conn).unwrap().len(), 1);
    }

    #[test]
    fn mark_run_sets_last_run() {
        let conn = mem();
        upsert(&conn, &sched()).unwrap();
        mark_run(&conn, "p1", 12345).unwrap();
        assert_eq!(get(&conn, "p1").unwrap().unwrap().last_run_at, Some(12345));
    }

    #[test]
    fn interval_floored_to_one() {
        let conn = mem();
        let mut s = sched();
        s.interval_minutes = 0;
        upsert(&conn, &s).unwrap();
        assert_eq!(get(&conn, "p1").unwrap().unwrap().interval_minutes, 1);
    }
}

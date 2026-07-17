use crate::database::migrations::now_ms;
use crate::domain::error::AppError;
use crate::domain::ids::EntityId;
use crate::scanner::types::{EntryType, ScanEntry, ScanSession, ScanSide};
use rusqlite::Connection;

/// Tạo phiên quét mới với trạng thái `running`.
pub fn create_scan_session(
    conn: &Connection,
    scan_id: &EntityId,
    profile_id: &EntityId,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO scan_sessions (id, profile_id, status, started_at)
         VALUES (?1,?2,'running',?3)",
        (scan_id.as_str(), profile_id.as_str(), now_ms()),
    )?;
    Ok(())
}

/// Cập nhật kết quả cuối cùng của phiên quét.
#[allow(clippy::too_many_arguments)]
pub fn finalize_scan_session(
    conn: &Connection,
    scan_id: &EntityId,
    status: &str,
    files_a: i64,
    files_b: i64,
    bytes_a: i64,
    bytes_b: i64,
    warnings: i64,
    errors: i64,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE scan_sessions
         SET status=?2, finished_at=?3, files_a=?4, files_b=?5,
             bytes_a=?6, bytes_b=?7, warning_count=?8, error_count=?9
         WHERE id=?1",
        (
            scan_id.as_str(),
            status,
            now_ms(),
            files_a,
            files_b,
            bytes_a,
            bytes_b,
            warnings,
            errors,
        ),
    )?;
    Ok(())
}

/// Đọc thông tin phiên quét.
pub fn get_scan_session(conn: &Connection, scan_id: &EntityId) -> Result<ScanSession, AppError> {
    let row = conn.query_row(
        "SELECT id, profile_id, status, started_at, finished_at,
                files_a, files_b, bytes_a, bytes_b, warning_count, error_count
         FROM scan_sessions WHERE id=?1",
        [scan_id.as_str()],
        |row| {
            Ok(ScanSession {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                status: row.get(2)?,
                started_at: row.get(3)?,
                finished_at: row.get(4)?,
                files_a: row.get(5)?,
                files_b: row.get(6)?,
                bytes_a: row.get(7)?,
                bytes_b: row.get(8)?,
                warning_count: row.get(9)?,
                error_count: row.get(10)?,
            })
        },
    )?;
    Ok(row)
}

/// Lưu một batch entry trong một transaction (05-Scanning §12).
pub fn insert_scan_entries(
    conn: &mut Connection,
    scan_id: &str,
    side: ScanSide,
    entries: &[ScanEntry],
) -> Result<(), AppError> {
    if entries.is_empty() {
        return Ok(());
    }
    let tx = conn.transaction()?;
    for e in entries {
        tx.execute(
            "INSERT OR REPLACE INTO scan_entries
             (scan_id, side, relative_path, comparison_key, absolute_path,
              entry_type, size_bytes, modified_ns, created_ns, readable, error_code)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            (
                scan_id,
                side.as_db(),
                &e.relative_path,
                &e.comparison_key,
                &e.absolute_path,
                e.entry_type.as_db(),
                e.size_bytes,
                e.modified_ns,
                e.created_ns,
                e.readable as i64,
                e.error_code.clone(),
            ),
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Đếm số entry đã quét của một phiên (dùng cho pagination preview).
#[allow(dead_code)]
pub fn count_scan_entries(
    conn: &Connection,
    scan_id: &str,
    side: Option<ScanSide>,
) -> Result<u64, AppError> {
    let (sql, params): (&str, Vec<String>) = match side {
        Some(s) => (
            "SELECT COUNT(*) FROM scan_entries WHERE scan_id=?1 AND side=?2",
            vec![scan_id.to_string(), s.as_db().to_string()],
        ),
        None => (
            "SELECT COUNT(*) FROM scan_entries WHERE scan_id=?1",
            vec![scan_id.to_string()],
        ),
    };
    let count: i64 = conn.query_row(sql, rusqlite::params_from_iter(params), |row| row.get(0))?;
    Ok(count.max(0) as u64)
}

/// Lấy toàn bộ entry của một phiên quét (dùng cho planner ghép cặp).
pub fn all_scan_entries(conn: &Connection, scan_id: &str) -> Result<Vec<ScanEntry>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT side, relative_path, comparison_key, absolute_path, entry_type,
                size_bytes, modified_ns, created_ns, readable, error_code
         FROM scan_entries WHERE scan_id=?1 ORDER BY comparison_key",
    )?;
    let rows = stmt.query_map([scan_id], |row| {
        let side_str: String = row.get(0)?;
        Ok(ScanEntry {
            side: if side_str == "B" {
                ScanSide::B
            } else {
                ScanSide::A
            },
            relative_path: row.get(1)?,
            comparison_key: row.get(2)?,
            absolute_path: row.get(3)?,
            entry_type: EntryType::from_db(&row.get::<_, String>(4)?),
            size_bytes: row.get(5)?,
            modified_ns: row.get(6)?,
            created_ns: row.get(7)?,
            readable: row.get::<_, i64>(8)? != 0,
            error_code: row.get(9)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Lấy danh sách entry (phân trang) để UI xem trước (Pha 3).
pub fn list_scan_entries(
    conn: &Connection,
    scan_id: &str,
    side: Option<ScanSide>,
    limit: i64,
    offset: i64,
) -> Result<Vec<ScanEntry>, AppError> {
    let mut sql = String::from(
        "SELECT side, relative_path, comparison_key, absolute_path, entry_type,
                size_bytes, modified_ns, created_ns, readable, error_code
         FROM scan_entries WHERE scan_id=?1",
    );
    let mut params: Vec<String> = vec![scan_id.to_string()];
    if let Some(s) = side {
        sql.push_str(" AND side=?2");
        params.push(s.as_db().to_string());
    }
    sql.push_str(" ORDER BY comparison_key LIMIT ?");
    params.push(limit.to_string());
    sql.push_str(" OFFSET ?");
    params.push(offset.to_string());

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(params), |row| {
        let side_str: String = row.get(0)?;
        Ok(ScanEntry {
            side: if side_str == "B" {
                ScanSide::B
            } else {
                ScanSide::A
            },
            relative_path: row.get(1)?,
            comparison_key: row.get(2)?,
            absolute_path: row.get(3)?,
            entry_type: EntryType::from_db(&row.get::<_, String>(4)?),
            size_bytes: row.get(5)?,
            modified_ns: row.get(6)?,
            created_ns: row.get(7)?,
            readable: row.get::<_, i64>(8)? != 0,
            error_code: row.get(9)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

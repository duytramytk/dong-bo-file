//! Lưu và đọc ràng buộc ổ đĩa (drive binding) cho từng phía của profile
//! (04-Data-Model §13, 09-Windows §11). Dùng volume serial để nhận diện USB
//! dù ký tự ổ đĩa thay đổi.

use crate::database::migrations::now_ms;
use crate::domain::error::AppError;
use rusqlite::Connection;

/// Một ràng buộc ổ đĩa của profile (một cho phía A hoặc B).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DriveBinding {
    pub id: String,
    pub profile_id: String,
    /// "a" hoặc "b".
    pub side: String,
    pub volume_serial: Option<String>,
    pub volume_label: Option<String>,
    pub filesystem: Option<String>,
    pub expected_root: Option<String>,
    pub last_drive_letter: Option<String>,
    pub auto_prompt: bool,
}

/// Thêm mới hoặc cập nhật binding (theo profile_id + side là duy nhất về mặt logic).
pub fn upsert(conn: &Connection, b: &DriveBinding) -> Result<(), AppError> {
    let now = now_ms();
    // Xóa binding cũ cùng (profile, side) rồi chèn lại để giữ một binding/phía.
    conn.execute(
        "DELETE FROM drive_bindings WHERE profile_id = ?1 AND side = ?2",
        rusqlite::params![b.profile_id, b.side],
    )?;
    conn.execute(
        "INSERT INTO drive_bindings
            (id, profile_id, side, volume_serial, volume_label, filesystem,
             expected_root, last_drive_letter, auto_prompt, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        rusqlite::params![
            b.id,
            b.profile_id,
            b.side,
            b.volume_serial,
            b.volume_label,
            b.filesystem,
            b.expected_root,
            b.last_drive_letter,
            b.auto_prompt as i64,
            now,
        ],
    )?;
    Ok(())
}

/// Liệt kê tất cả binding của một profile.
pub fn list_for_profile(
    conn: &Connection,
    profile_id: &str,
) -> Result<Vec<DriveBinding>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, profile_id, side, volume_serial, volume_label, filesystem,
                expected_root, last_drive_letter, auto_prompt
         FROM drive_bindings WHERE profile_id = ?1 ORDER BY side",
    )?;
    let rows = stmt.query_map([profile_id], row_to_binding)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Liệt kê tất cả binding có cùng volume serial (nhận diện khi cắm USB).
pub fn list_by_serial(conn: &Connection, serial: &str) -> Result<Vec<DriveBinding>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, profile_id, side, volume_serial, volume_label, filesystem,
                expected_root, last_drive_letter, auto_prompt
         FROM drive_bindings WHERE volume_serial = ?1",
    )?;
    let rows = stmt.query_map([serial], row_to_binding)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Xóa một binding theo id.
pub fn delete(conn: &Connection, id: &str) -> Result<(), AppError> {
    conn.execute("DELETE FROM drive_bindings WHERE id = ?1", [id])?;
    Ok(())
}

fn row_to_binding(row: &rusqlite::Row<'_>) -> rusqlite::Result<DriveBinding> {
    let auto_prompt: i64 = row.get(8)?;
    Ok(DriveBinding {
        id: row.get(0)?,
        profile_id: row.get(1)?,
        side: row.get(2)?,
        volume_serial: row.get(3)?,
        volume_label: row.get(4)?,
        filesystem: row.get(5)?,
        expected_root: row.get(6)?,
        last_drive_letter: row.get(7)?,
        auto_prompt: auto_prompt != 0,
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

    fn binding(id: &str, side: &str, serial: &str) -> DriveBinding {
        DriveBinding {
            id: id.into(),
            profile_id: "p1".into(),
            side: side.into(),
            volume_serial: Some(serial.into()),
            volume_label: Some("USB".into()),
            filesystem: Some("NTFS".into()),
            expected_root: Some("E:\\".into()),
            last_drive_letter: Some("E:".into()),
            auto_prompt: true,
        }
    }

    #[test]
    fn upsert_then_list_roundtrip() {
        let conn = mem();
        upsert(&conn, &binding("d1", "a", "AAAA1111")).unwrap();
        let list = list_for_profile(&conn, "p1").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].volume_serial.as_deref(), Some("AAAA1111"));
        assert!(list[0].auto_prompt);
    }

    #[test]
    fn upsert_replaces_same_side() {
        let conn = mem();
        upsert(&conn, &binding("d1", "a", "AAAA1111")).unwrap();
        upsert(&conn, &binding("d2", "a", "BBBB2222")).unwrap();
        let list = list_for_profile(&conn, "p1").unwrap();
        assert_eq!(list.len(), 1, "một binding cho mỗi phía");
        assert_eq!(list[0].volume_serial.as_deref(), Some("BBBB2222"));
    }

    #[test]
    fn list_by_serial_matches() {
        let conn = mem();
        upsert(&conn, &binding("d1", "a", "AAAA1111")).unwrap();
        upsert(&conn, &binding("d2", "b", "AAAA1111")).unwrap();
        let hits = list_by_serial(&conn, "AAAA1111").unwrap();
        assert_eq!(hits.len(), 2);
    }

    #[test]
    fn delete_removes_binding() {
        let conn = mem();
        upsert(&conn, &binding("d1", "a", "AAAA1111")).unwrap();
        delete(&conn, "d1").unwrap();
        assert!(list_for_profile(&conn, "p1").unwrap().is_empty());
    }
}

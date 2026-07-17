//! Lưu và đọc snapshot baseline cho đồng bộ hai chiều (06-Sync §8, GĐ8).
//!
//! Snapshot ghi lại trạng thái từng phía theo `comparison_key` sau lần đồng bộ
//! thành công gần nhất, dùng để phát hiện bên nào đã thay đổi hoặc bị xóa ở lần
//! chạy kế tiếp. Baseline được thay thế toàn bộ mỗi lần lưu (chỉ giữ trạng thái
//! mới nhất theo profile).

use crate::database::migrations::now_ms;
use crate::domain::error::AppError;
use crate::scanner::types::{ScanEntry, ScanSide};
use rusqlite::Connection;
use std::collections::HashMap;

/// Trạng thái đã lưu của một phía cho một key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotSide {
    pub size: Option<i64>,
    pub modified_ns: Option<i64>,
    pub hash: Option<String>,
}

/// Cặp trạng thái baseline (A0, B0) cho một comparison_key. `None` nghĩa là phía
/// đó không tồn tại trong snapshot (chưa từng được đồng bộ).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SnapshotPair {
    pub relative_path: String,
    pub a: Option<SnapshotSide>,
    pub b: Option<SnapshotSide>,
}

/// Ghi lại snapshot baseline cho profile từ các scan entry (thay thế toàn bộ).
pub fn save_snapshot(
    conn: &mut Connection,
    profile_id: &str,
    entries: &[ScanEntry],
) -> Result<(), AppError> {
    let mut map: HashMap<String, SnapshotPair> = HashMap::new();
    for e in entries {
        let pair = map.entry(e.comparison_key.clone()).or_default();
        if pair.relative_path.is_empty() {
            pair.relative_path = e.relative_path.clone();
        }
        let side = SnapshotSide {
            size: e.size_bytes,
            modified_ns: e.modified_ns,
            hash: None,
        };
        match e.side {
            ScanSide::A => pair.a = Some(side),
            ScanSide::B => pair.b = Some(side),
        }
    }

    let tx = conn.transaction()?;
    tx.execute(
        "DELETE FROM sync_snapshots WHERE profile_id = ?1",
        [profile_id],
    )?;
    let now = now_ms();
    {
        let mut stmt = tx.prepare(
            "INSERT INTO sync_snapshots
                (profile_id, comparison_key, relative_path,
                 a_exists, a_size, a_modified_ns, a_hash,
                 b_exists, b_size, b_modified_ns, b_hash, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        )?;
        for (key, pair) in &map {
            let a = pair.a.as_ref();
            let b = pair.b.as_ref();
            stmt.execute(rusqlite::params![
                profile_id,
                key,
                pair.relative_path,
                a.is_some() as i64,
                a.and_then(|s| s.size),
                a.and_then(|s| s.modified_ns),
                a.and_then(|s| s.hash.clone()),
                b.is_some() as i64,
                b.and_then(|s| s.size),
                b.and_then(|s| s.modified_ns),
                b.and_then(|s| s.hash.clone()),
                now,
            ])?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Đọc snapshot baseline của profile thành map theo comparison_key.
pub fn load_snapshot(
    conn: &Connection,
    profile_id: &str,
) -> Result<HashMap<String, SnapshotPair>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT comparison_key, relative_path,
                a_exists, a_size, a_modified_ns, a_hash,
                b_exists, b_size, b_modified_ns, b_hash
         FROM sync_snapshots WHERE profile_id = ?1",
    )?;
    let rows = stmt.query_map([profile_id], |row| {
        let key: String = row.get(0)?;
        let relative_path: String = row.get(1)?;
        let a_exists: i64 = row.get(2)?;
        let b_exists: i64 = row.get(6)?;
        let a = if a_exists != 0 {
            Some(SnapshotSide {
                size: row.get(3)?,
                modified_ns: row.get(4)?,
                hash: row.get(5)?,
            })
        } else {
            None
        };
        let b = if b_exists != 0 {
            Some(SnapshotSide {
                size: row.get(7)?,
                modified_ns: row.get(8)?,
                hash: row.get(9)?,
            })
        } else {
            None
        };
        Ok((
            key,
            SnapshotPair {
                relative_path,
                a,
                b,
            },
        ))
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
    use crate::scanner::types::{EntryType, ScanEntry, ScanSide};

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

    fn entry(side: ScanSide, key: &str, size: i64, mtime: i64) -> ScanEntry {
        ScanEntry {
            side,
            relative_path: key.into(),
            comparison_key: key.into(),
            absolute_path: format!("/x/{key}"),
            entry_type: EntryType::RegularFile,
            size_bytes: Some(size),
            modified_ns: Some(mtime),
            created_ns: Some(mtime),
            readable: true,
            error_code: None,
        }
    }

    #[test]
    fn save_then_load_roundtrip() {
        let mut conn = mem();
        let entries = vec![
            entry(ScanSide::A, "doc.txt", 10, 100),
            entry(ScanSide::B, "doc.txt", 10, 100),
            entry(ScanSide::A, "only_a.txt", 5, 50),
        ];
        save_snapshot(&mut conn, "p1", &entries).unwrap();
        let map = load_snapshot(&conn, "p1").unwrap();

        assert_eq!(map.len(), 2);
        let doc = &map["doc.txt"];
        assert_eq!(doc.a.as_ref().unwrap().size, Some(10));
        assert_eq!(doc.b.as_ref().unwrap().modified_ns, Some(100));
        let only = &map["only_a.txt"];
        assert!(only.a.is_some());
        assert!(only.b.is_none(), "phía B phải vắng trong snapshot");
    }

    #[test]
    fn save_replaces_previous_snapshot() {
        let mut conn = mem();
        save_snapshot(&mut conn, "p1", &[entry(ScanSide::A, "old.txt", 1, 1)]).unwrap();
        save_snapshot(&mut conn, "p1", &[entry(ScanSide::A, "new.txt", 2, 2)]).unwrap();
        let map = load_snapshot(&conn, "p1").unwrap();
        assert_eq!(map.len(), 1);
        assert!(map.contains_key("new.txt"), "snapshot cũ phải bị thay thế");
    }

    #[test]
    fn load_empty_when_no_snapshot() {
        let conn = mem();
        let map = load_snapshot(&conn, "p1").unwrap();
        assert!(map.is_empty());
    }
}

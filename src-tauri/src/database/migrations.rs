use crate::domain::error::AppError;
use rusqlite::Connection;

/// Migration được nhúng compile-time để không phụ thuộc vào file ngoài khi bundle.
const MIGRATIONS: &[(&str, &str)] = &[
    (
        "0001_profiles",
        include_str!("../../migrations/0001_profiles.sql"),
    ),
    (
        "0002_scan",
        include_str!("../../migrations/0002_scan.sql"),
    ),
    (
        "0003_plans",
        include_str!("../../migrations/0003_plans.sql"),
    ),
    (
        "0004_sync",
        include_str!("../../migrations/0004_sync.sql"),
    ),
    (
        "0005_snapshots",
        include_str!("../../migrations/0005_snapshots.sql"),
    ),
    (
        "0006_drive_bindings",
        include_str!("../../migrations/0006_drive_bindings.sql"),
    ),
    (
        "0007_settings",
        include_str!("../../migrations/0007_settings.sql"),
    ),
    (
        "0008_schedules",
        include_str!("../../migrations/0008_schedules.sql"),
    ),
];

/// Tạo bảng `schema_migrations` (nếu chưa có) và chạy các migration theo thứ tự.
/// Không sửa migration đã phát hành; chỉ thêm migration mới (04-Data-Model §14).
pub fn run_migrations(conn: &mut Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version TEXT PRIMARY KEY,
            applied_at INTEGER NOT NULL
        );",
    )?;

    let tx = conn.transaction()?;
    for (version, sql) in MIGRATIONS {
        let already: bool = tx
            .query_row(
                "SELECT 1 FROM schema_migrations WHERE version = ?1",
                [version],
                |_| Ok(true),
            )
            .unwrap_or(false);
        if already {
            continue;
        }
        tx.execute_batch(sql)?;
        let now = now_ms();
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            (version, now),
        )?;
        tracing::info!("applied migration {version}");
    }
    tx.commit()?;
    Ok(())
}

/// Tổng số migration được nhúng trong binary.
pub fn embedded_count() -> usize {
    MIGRATIONS.len()
}

/// Số migration đã áp dụng vào database hiện tại (0 nếu bảng chưa tồn tại).
pub fn applied_count(conn: &Connection) -> usize {
    conn.query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| {
        row.get::<_, i64>(0)
    })
    .map(|n| n as usize)
    .unwrap_or(0)
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

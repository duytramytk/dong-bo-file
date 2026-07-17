use crate::database::connection::open_database;
use crate::database::migrations::{applied_count, embedded_count, now_ms, run_migrations};
use rusqlite::Connection;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// Trạng thái chung của ứng dụng (03-Technical-Architecture §4).
/// Không dùng một Mutex lớn cho mọi state; DB có connection riêng,
/// jobs/scan/plan dùng registry token để hủy an toàn (Pha 2/3).
pub struct AppState {
    pub db: Mutex<Connection>,
    /// Token hủy theo scan_id; luồng quét kiểm tra định kỳ để dừng sớm.
    pub scan_tokens: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Token hủy theo plan_id; luồng tạo plan kiểm tra định kỳ.
    pub plan_tokens: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Token hủy theo session_id; luồng chạy đồng bộ kiểm tra định kỳ.
    pub sync_tokens: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl AppState {
    pub fn new(db_path: PathBuf) -> Result<Self, crate::domain::error::AppError> {
        let mut conn = open_database(&db_path)?;
        backup_before_migration(&conn, &db_path);
        run_migrations(&mut conn)?;
        Ok(AppState {
            db: Mutex::new(conn),
            scan_tokens: Mutex::new(HashMap::new()),
            plan_tokens: Mutex::new(HashMap::new()),
            sync_tokens: Mutex::new(HashMap::new()),
        })
    }
}

/// Sao lưu database trước khi chạy migration lớn (04-Data-Model §14).
/// Chỉ backup khi DB đã có migration cũ (đang nâng cấp) và còn migration chờ áp
/// dụng. Best-effort: lỗi backup không chặn khởi động (đã log).
fn backup_before_migration(conn: &Connection, db_path: &std::path::Path) {
    let applied = applied_count(conn);
    // DB mới tinh (chưa có migration nào) thì không có gì để mất.
    if applied == 0 || applied >= embedded_count() {
        return;
    }
    if !db_path.exists() {
        return;
    }
    // Ép WAL ghi vào file chính trước khi copy để backup đầy đủ.
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    let backup = db_path.with_file_name(format!(
        "{}.pre-migrate-{}.bak",
        db_path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "folder_sync.db".into()),
        now_ms()
    ));
    match std::fs::copy(db_path, &backup) {
        Ok(_) => tracing::info!("đã sao lưu database trước migration: {:?}", backup),
        Err(e) => tracing::warn!("không sao lưu được database trước migration: {e}"),
    }
}

/// Thư mục dữ liệu ứng dụng, đặt cạnh executable (không nằm trong thư mục profile).
pub fn app_data_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Đường dẫn database mặc định bên cạnh executable (không nằm trong thư mục profile).
pub fn default_db_path() -> PathBuf {
    app_data_dir().join("folder_sync.db")
}

/// Thư mục chứa log ứng dụng (13-Observability §9).
pub fn log_dir() -> PathBuf {
    app_data_dir().join("logs")
}

use crate::app_state::{log_dir, AppState};
use crate::domain::error::AppError;
use crate::telemetry::diagnostics::{self, LogTail};
use std::path::PathBuf;

/// Trả về các dòng log gần nhất để hiển thị trong log viewer (GĐ6).
#[tauri::command]
pub async fn logs_tail(max_lines: Option<usize>) -> Result<LogTail, AppError> {
    let lines = diagnostics::tail_log(max_lines.unwrap_or(500));
    Ok(LogTail {
        lines,
        log_dir: log_dir().to_string_lossy().into_owned(),
    })
}

/// Xóa các file log đã xoay vòng; trả về số file đã xóa.
#[tauri::command]
pub async fn logs_clear() -> Result<usize, AppError> {
    Ok(diagnostics::clear_logs())
}

/// Mở thư mục log trong Explorer (chỉ đường dẫn cố định, không lệnh tùy ý).
#[tauri::command]
pub async fn logs_open_folder() -> Result<(), AppError> {
    let dir = log_dir();
    std::fs::create_dir_all(&dir)?;
    open_in_explorer(&dir)
}

/// Xuất diagnostic bundle (ZIP) ra `dest_path`. `redact` ẩn đường dẫn tuyệt đối.
#[tauri::command]
pub async fn diagnostic_export(
    state: tauri::State<'_, AppState>,
    dest_path: String,
    redact: Option<bool>,
) -> Result<String, AppError> {
    let out = PathBuf::from(&dest_path);
    let conn = state.db.lock().unwrap();
    diagnostics::build_bundle(&conn, &out, redact.unwrap_or(true))?;
    Ok(out.to_string_lossy().into_owned())
}

#[cfg(windows)]
fn open_in_explorer(dir: &std::path::Path) -> Result<(), AppError> {
    std::process::Command::new("explorer")
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| AppError::Internal(format!("không mở được Explorer: {e}")))
}

#[cfg(not(windows))]
fn open_in_explorer(_dir: &std::path::Path) -> Result<(), AppError> {
    Ok(())
}

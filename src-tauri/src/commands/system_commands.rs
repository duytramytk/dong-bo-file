//! Lệnh hệ thống: autostart và điều khiển cửa sổ/tray (GĐ9, 09-Windows §12).

use crate::domain::error::AppError;
use crate::platform::autostart;

/// Trạng thái chạy cùng Windows hiện tại.
#[tauri::command]
pub fn autostart_get() -> Result<bool, AppError> {
    Ok(autostart::is_autostart_enabled())
}

/// Bật/tắt chạy cùng Windows.
#[tauri::command]
pub fn autostart_set(enable: bool) -> Result<(), AppError> {
    autostart::set_autostart(enable).map_err(AppError::Internal)
}

/// Ẩn cửa sổ chính (thu nhỏ xuống tray).
#[tauri::command]
pub fn window_hide(window: tauri::Window) -> Result<(), AppError> {
    window
        .hide()
        .map_err(|e| AppError::Internal(format!("không ẩn được cửa sổ: {e}")))
}

/// Hiện lại cửa sổ chính từ tray.
#[tauri::command]
pub fn window_show(window: tauri::Window) -> Result<(), AppError> {
    window
        .show()
        .and_then(|_| window.set_focus())
        .map_err(|e| AppError::Internal(format!("không hiện được cửa sổ: {e}")))
}

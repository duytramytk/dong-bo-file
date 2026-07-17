//! Lệnh đọc/ghi cấu hình ứng dụng (GĐ9).

use crate::database::settings_repository;
use crate::domain::error::AppError;
use crate::AppState;
use std::collections::HashMap;

#[tauri::command]
pub fn settings_get_all(
    state: tauri::State<AppState>,
) -> Result<HashMap<String, String>, AppError> {
    let conn = state.db.lock().unwrap();
    settings_repository::get_all(&conn)
}

#[tauri::command]
pub fn settings_get(
    state: tauri::State<AppState>,
    key: String,
) -> Result<Option<String>, AppError> {
    let conn = state.db.lock().unwrap();
    settings_repository::get(&conn, &key)
}

#[tauri::command]
pub fn settings_set(
    state: tauri::State<AppState>,
    key: String,
    value: String,
) -> Result<(), AppError> {
    let conn = state.db.lock().unwrap();
    settings_repository::set(&conn, &key, &value)
}

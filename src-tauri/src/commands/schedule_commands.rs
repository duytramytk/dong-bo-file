//! Lệnh cấu hình lịch tự động đồng bộ (GĐ9).

use crate::database::migrations::now_ms;
use crate::domain::error::AppError;
use crate::scheduler::{self, repository, Schedule};
use crate::AppState;
use serde::Deserialize;

#[tauri::command]
pub fn schedule_get(
    state: tauri::State<AppState>,
    profile_id: String,
) -> Result<Option<Schedule>, AppError> {
    let conn = state.db.lock().unwrap();
    repository::get(&conn, &profile_id)
}

/// Payload cấu hình lịch từ frontend.
#[derive(Debug, Clone, Deserialize)]
pub struct ScheduleInput {
    pub profile_id: String,
    pub enabled: bool,
    pub interval_minutes: i64,
    #[serde(default)]
    pub run_on_startup: bool,
}

#[tauri::command]
pub fn schedule_set(
    state: tauri::State<AppState>,
    input: ScheduleInput,
) -> Result<Schedule, AppError> {
    let conn = state.db.lock().unwrap();
    // Giữ nguyên last_run_at đã có nếu cập nhật lịch hiện hữu.
    let last_run_at = repository::get(&conn, &input.profile_id)?.and_then(|s| s.last_run_at);
    let schedule = Schedule {
        profile_id: input.profile_id,
        enabled: input.enabled,
        interval_minutes: input.interval_minutes.max(1),
        run_on_startup: input.run_on_startup,
        last_run_at,
    };
    repository::upsert(&conn, &schedule)?;
    Ok(schedule)
}

/// Danh sách profile đang đến hạn ngay bây giờ (theo scheduler thuần).
#[tauri::command]
pub fn schedule_list_due(state: tauri::State<AppState>) -> Result<Vec<String>, AppError> {
    let conn = state.db.lock().unwrap();
    let enabled = repository::list_enabled(&conn)?;
    Ok(scheduler::due_profile_ids(&enabled, now_ms()))
}

/// Mốc thời gian dự kiến chạy kế tiếp (epoch ms) của một profile.
#[tauri::command]
pub fn schedule_next_run(
    state: tauri::State<AppState>,
    profile_id: String,
) -> Result<Option<i64>, AppError> {
    let conn = state.db.lock().unwrap();
    Ok(repository::get(&conn, &profile_id)?
        .as_ref()
        .and_then(scheduler::next_run_at))
}

/// Đánh dấu một profile vừa được chạy (frontend gọi sau khi dispatch sync).
#[tauri::command]
pub fn schedule_mark_run(
    state: tauri::State<AppState>,
    profile_id: String,
) -> Result<(), AppError> {
    let conn = state.db.lock().unwrap();
    repository::mark_run(&conn, &profile_id, now_ms())
}

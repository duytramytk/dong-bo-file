use crate::app_state::AppState;
use crate::database::profile_repository::get_profile;
use crate::database::sync_repository::get_session;
use crate::domain::error::AppError;
use crate::domain::ids::EntityId;
use crate::engine::sync_engine::{begin_session, run_sync, session_report};
use crate::engine::types::{
    RecoverySessionInfo, SyncActionRow, SyncSessionRow, SyncStartResult,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::Manager;

/// Báo lỗi sớm nếu ổ đích không còn đủ dung lượng cho lượng dữ liệu cần ghi
/// (07-Safety §9). Bỏ qua kiểm tra nếu không xác định được dung lượng trống.
fn check_free_space(folder: &str, needed: u64) -> Result<(), AppError> {
    if needed == 0 {
        return Ok(());
    }
    if let Some(free) = crate::platform::filesystem::free_space(std::path::Path::new(folder)) {
        if free < needed {
            tracing::warn!("Không đủ dung lượng ở {folder}: cần {needed}, còn {free}");
            return Err(AppError::DiskFull);
        }
    }
    Ok(())
}

/// Từ chối chạy nếu plan còn mục đã chọn mà engine chưa hỗ trợ (conflict/keep_both/rename).
fn reject_unsupported_selected(
    items: &[crate::planner::types::PlanItem],
) -> Result<(), AppError> {
    let bad: Vec<&str> = items
        .iter()
        .filter(|i| i.action.is_unsupported_execution())
        .map(|i| i.action.as_db())
        .collect();
    if bad.is_empty() {
        return Ok(());
    }
    let kinds: Vec<&str> = {
        let mut v = bad;
        v.sort_unstable();
        v.dedup();
        v
    };
    Err(AppError::Internal(format!(
        "Kế hoạch còn hành động chưa hỗ trợ ({}) đã được chọn. Bỏ chọn các mục conflict/keep_both/rename hoặc đổi chế độ đồng bộ.",
        kinds.join(", ")
    )))
}

/// Bắt đầu chạy đồng bộ nền cho một plan đã chọn. Trả về session_id ngay;
/// tiến trình/kết thúc được phát qua sự kiện `sync-progress` / `sync-finished`.
#[tauri::command]
pub async fn sync_start(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    profile_id: String,
    plan_id: String,
) -> Result<SyncStartResult, AppError> {
    let pid = EntityId::from_string(&profile_id);

    // Lấy cấu hình profile + số byte cần ghi mỗi phía (không giữ lock lâu).
    let (folder_a, folder_b, verify_policy, need_a, need_b) = {
        let conn = state.db.lock().unwrap();
        let profile = get_profile(&conn, &pid)?;
        let items = crate::database::sync_repository::load_selected_plan_items(&conn, &plan_id)?;
        reject_unsupported_selected(&items)?;
        let (need_a, need_b) = crate::engine::sync_engine::required_bytes_by_side(&items);
        (
            profile.folder_a.clone(),
            profile.folder_b.clone(),
            profile.verify_policy,
            need_a,
            need_b,
        )
    };

    // Kiểm tra dung lượng đĩa trước khi tạo phiên (07-Safety §9).
    check_free_space(&folder_a, need_a)?;
    check_free_space(&folder_b, need_b)?;

    // Tạo session (ghi vào DB) và lấy session_id.
    let result = begin_session(&profile_id, &plan_id)?;
    let session_id = result.session_id.clone();

    let cancel = Arc::new(AtomicBool::new(false));
    state
        .sync_tokens
        .lock()
        .unwrap()
        .insert(session_id.clone(), cancel.clone());

    let started = Instant::now();
    tauri::async_runtime::spawn_blocking(move || {
        run_sync(
            &app,
            &session_id,
            &plan_id,
            &folder_a,
            &folder_b,
            verify_policy,
            cancel,
            started,
            None,
        );
        let s = app.state::<AppState>();
        s.sync_tokens.lock().unwrap().remove(&session_id);
    });

    Ok(result)
}

/// Thử lại các action đã THẤT BẠI của một phiên: tạo phiên mới chỉ chạy tập con
/// đó (GĐ6). Vẫn qua các gate an toàn (dung lượng đĩa) như phiên thường.
#[tauri::command]
pub async fn sync_retry_failed(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    session_id: String,
) -> Result<SyncStartResult, AppError> {
    let (profile_id, plan_id, folder_a, folder_b, verify_policy, id_set, need_a, need_b) = {
        let conn = state.db.lock().unwrap();
        let old = get_session(&conn, &EntityId::from_string(&session_id))?;
        let actions = crate::database::sync_repository::list_actions(&conn, &session_id)?;
        let id_set: std::collections::HashSet<String> = actions
            .into_iter()
            .filter(|a| a.status == "failed")
            .map(|a| a.plan_item_id)
            .collect();
        if id_set.is_empty() {
            return Err(AppError::Internal(
                "Không có thao tác thất bại để thử lại.".into(),
            ));
        }
        let profile = get_profile(&conn, &EntityId::from_string(&old.profile_id))?;
        let items: Vec<_> = crate::database::sync_repository::load_selected_plan_items(
            &conn, &old.plan_id,
        )?
        .into_iter()
        .filter(|i| id_set.contains(&i.id))
        .collect();
        reject_unsupported_selected(&items)?;
        let (need_a, need_b) = crate::engine::sync_engine::required_bytes_by_side(&items);
        (
            old.profile_id.clone(),
            old.plan_id.clone(),
            profile.folder_a.clone(),
            profile.folder_b.clone(),
            profile.verify_policy,
            id_set,
            need_a,
            need_b,
        )
    };

    check_free_space(&folder_a, need_a)?;
    check_free_space(&folder_b, need_b)?;

    let result = begin_session(&profile_id, &plan_id)?;
    let new_session_id = result.session_id.clone();

    let cancel = Arc::new(AtomicBool::new(false));
    state
        .sync_tokens
        .lock()
        .unwrap()
        .insert(new_session_id.clone(), cancel.clone());

    let started = Instant::now();
    tauri::async_runtime::spawn_blocking(move || {
        run_sync(
            &app,
            &new_session_id,
            &plan_id,
            &folder_a,
            &folder_b,
            verify_policy,
            cancel,
            started,
            Some(id_set),
        );
        let s = app.state::<AppState>();
        s.sync_tokens.lock().unwrap().remove(&new_session_id);
    });

    Ok(result)
}

/// Xuất báo cáo phiên ra file (JSON hoặc CSV) tại đường dẫn người dùng chọn.
#[tauri::command]
pub fn sync_export_report(
    session_id: String,
    path: String,
    format: String,
) -> Result<(), AppError> {
    let (session, actions) = session_report(&session_id)?;
    let fmt = crate::engine::report::ReportFormat::from_str(&format);
    let content = crate::engine::report::build_report(&session, &actions, fmt)?;
    std::fs::write(&path, content)?;
    Ok(())
}

/// Yêu cầu hủy một phiên đồng bộ đang chạy (an toàn, idempotent).
#[tauri::command]
pub fn sync_cancel(state: tauri::State<AppState>, session_id: String) -> Result<(), AppError> {
    let tokens = state.sync_tokens.lock().unwrap();
    if let Some(tok) = tokens.get(&session_id) {
        tok.store(true, Ordering::Relaxed);
    }
    // Nếu token đã bị xoá (chạy xong) thì coi như đã hủy/hoàn tất: không lỗi.
    Ok(())
}

/// Truy vấn trạng thái hiện tại của một phiên đồng bộ.
#[tauri::command]
pub fn sync_status(
    state: tauri::State<AppState>,
    session_id: String,
) -> Result<SyncSessionRow, AppError> {
    let conn = state.db.lock().unwrap();
    get_session(&conn, &EntityId::from_string(session_id))
}

/// Lấy báo cáo phiên (session + các action đã thực thi) để UI hiển thị.
#[tauri::command]
pub fn sync_report(
    session_id: String,
) -> Result<(SyncSessionRow, Vec<SyncActionRow>), AppError> {
    session_report(&session_id)
}

/// Lấy lịch sử các phiên đồng bộ của một profile.
#[tauri::command]
pub fn sync_sessions(
    state: tauri::State<AppState>,
    profile_id: String,
) -> Result<Vec<SyncSessionRow>, AppError> {
    let conn = state.db.lock().unwrap();
    crate::database::sync_repository::list_sessions(&conn, &profile_id)
}

/// Danh sách phiên bị gián đoạn (crash) cần người dùng xử lý (07-Safety §6).
#[tauri::command]
pub fn recovery_pending(
    state: tauri::State<AppState>,
) -> Result<Vec<RecoverySessionInfo>, AppError> {
    let conn = state.db.lock().unwrap();
    crate::database::sync_repository::list_interrupted_sessions(&conn)
}

/// Người dùng bỏ qua một phiên gián đoạn (dữ liệu đã reconcile an toàn).
#[tauri::command]
pub fn recovery_dismiss(
    state: tauri::State<AppState>,
    session_id: String,
) -> Result<(), AppError> {
    let conn = state.db.lock().unwrap();
    crate::database::sync_repository::dismiss_interrupted_session(
        &conn,
        &EntityId::from_string(session_id),
    )
}

/// Bắt đầu khôi phục (rollback) một phiên đồng bộ về trạng thái trước khi chạy.
/// Tiến trình/kết thúc phát qua sự kiện `rollback-progress` / `rollback-finished`.
/// Dùng chung `sync_tokens` với cancel, nên `sync_cancel` cũng hủy được rollback.
#[tauri::command]
pub async fn sync_rollback(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    session_id: String,
) -> Result<(), AppError> {
    let cancel = Arc::new(AtomicBool::new(false));
    state
        .sync_tokens
        .lock()
        .unwrap()
        .insert(session_id.clone(), cancel.clone());
    let started = Instant::now();
    tauri::async_runtime::spawn_blocking(move || {
        crate::engine::sync_engine::run_rollback(&app, &session_id, cancel, started);
        let s = app.state::<AppState>();
        s.sync_tokens.lock().unwrap().remove(&session_id);
    });
    Ok(())
}

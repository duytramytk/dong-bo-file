use crate::app_state::AppState;
use crate::database::plan_repository::{
    create_plan, get_plan, get_plan_summary, list_plan_items, set_item_resolution,
    set_item_selected,
};
use crate::database::profile_repository::get_profile;
use crate::domain::error::AppError;
use crate::domain::ids::EntityId;
use crate::planner::core::{resolve_conflict_choice, run_plan};
use crate::planner::types::{ActionKind, PlanBuildResult, PlanItem, PlanRecord, PlanSummary};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::Manager;

/// Bắt đầu tạo plan nền từ một phiên quét. Trả về plan_id ngay.
#[tauri::command]
pub async fn plan_build(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    profile_id: String,
    scan_id: String,
) -> Result<PlanBuildResult, AppError> {
    let pid = EntityId::from_string(profile_id);
    let (sync_mode, verify_policy, conflict_policy) = {
        let conn = state.db.lock().unwrap();
        let profile = get_profile(&conn, &pid)?;
        (
            profile.sync_mode,
            profile.verify_policy,
            profile.conflict_policy,
        )
    };

    let plan_id = EntityId::new();
    {
        let conn = state.db.lock().unwrap();
        create_plan(&conn, &plan_id, &EntityId::from_string(&scan_id), &pid)?;
    }

    let cancel = Arc::new(AtomicBool::new(false));
    state
        .plan_tokens
        .lock()
        .unwrap()
        .insert(plan_id.to_string(), cancel.clone());

    let plan_id_s = plan_id.to_string();
    let scan_id_s = scan_id.clone();
    let started = Instant::now();

    tauri::async_runtime::spawn_blocking(move || {
        run_plan(
            &app,
            &plan_id_s,
            &scan_id_s,
            sync_mode,
            verify_policy,
            conflict_policy,
            cancel,
            started,
        );
        let s = app.state::<AppState>();
        s.plan_tokens.lock().unwrap().remove(&plan_id_s);
    });

    Ok(PlanBuildResult {
        plan_id: plan_id.to_string(),
    })
}

/// Hủy tạo plan đang chạy (idempotent).
#[tauri::command]
pub fn plan_cancel(state: tauri::State<AppState>, plan_id: String) -> Result<(), AppError> {
    let tokens = state.plan_tokens.lock().unwrap();
    if let Some(tok) = tokens.get(&plan_id) {
        tok.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// Trạng thái plan.
#[tauri::command]
pub fn plan_status(state: tauri::State<AppState>, plan_id: String) -> Result<PlanRecord, AppError> {
    let conn = state.db.lock().unwrap();
    get_plan(&conn, &EntityId::from_string(plan_id))
}

/// Tóm tắt plan (phản ánh lựa chọn hiện tại của người dùng).
#[tauri::command]
pub fn plan_summary(
    state: tauri::State<AppState>,
    plan_id: String,
) -> Result<PlanSummary, AppError> {
    let conn = state.db.lock().unwrap();
    get_plan_summary(&conn, &plan_id)
}

/// Đánh giá nguy hiểm của plan theo lựa chọn hiện tại (07-Safety §10). Frontend
/// gọi trước khi chạy để hiển thị cảnh báo/xác nhận nếu cần.
#[tauri::command]
pub fn plan_risk(
    state: tauri::State<AppState>,
    plan_id: String,
) -> Result<crate::engine::risk::RiskAssessment, AppError> {
    let conn = state.db.lock().unwrap();
    let items = crate::database::sync_repository::load_selected_plan_items(&conn, &plan_id)?;
    let summary = get_plan_summary(&conn, &plan_id)?;
    Ok(crate::engine::risk::assess_plan_risk(
        &items,
        summary.total_items,
        crate::engine::risk::RiskThresholds::default(),
    ))
}

/// Lấy danh sách mục plan (phân trang + lọc).
#[tauri::command]
pub fn plan_items(
    state: tauri::State<AppState>,
    plan_id: String,
    action: Option<String>,
    risk: Option<String>,
    only_selected: Option<bool>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<PlanItem>, AppError> {
    let conn = state.db.lock().unwrap();
    let action_filter = action.as_deref().and_then(action_from_str);
    list_plan_items(
        &conn,
        &plan_id,
        action_filter,
        risk.as_deref(),
        only_selected,
        limit.unwrap_or(500),
        offset.unwrap_or(0),
    )
}

/// Cập nhật chọn/bỏ chọn một mục plan.
#[tauri::command]
pub fn plan_item_set_selected(
    state: tauri::State<AppState>,
    plan_id: String,
    item_id: String,
    selected: bool,
) -> Result<(), AppError> {
    let conn = state.db.lock().unwrap();
    set_item_selected(&conn, &plan_id, &item_id, selected)?;
    // Cập nhật lại selected_count/total_copy_bytes của plan.
    let summary = get_plan_summary(&conn, &plan_id)?;
    conn.execute(
        "UPDATE sync_plans SET selected_count=?2, total_copy_bytes=?3 WHERE id=?1",
        (
            &plan_id,
            summary.selected_items as i64,
            summary.total_copy_bytes as i64,
        ),
    )?;
    Ok(())
}

/// Giải quyết một mục conflict: đổi action thành prefer A/B, keep_both hoặc skip.
#[tauri::command]
pub fn plan_item_resolve(
    state: tauri::State<AppState>,
    plan_id: String,
    item_id: String,
    resolution: String,
) -> Result<PlanItem, AppError> {
    let conn = state.db.lock().unwrap();
    let items = list_plan_items(&conn, &plan_id, None, None, None, 10_000, 0)?;
    let item = items
        .into_iter()
        .find(|i| i.id == item_id)
        .ok_or_else(|| AppError::Internal("Không tìm thấy mục plan".into()))?;
    if item.action != ActionKind::Conflict {
        return Err(AppError::Internal(
            "Chỉ giải quyết được mục đang ở trạng thái conflict".into(),
        ));
    }
    // build_plan luôn ghi mtime/size A → source_*, B → destination_* (kể cả Conflict).
    let has_a = item.source_modified_ns.is_some() || item.source_size.is_some();
    let has_b = item.destination_modified_ns.is_some() || item.destination_size.is_some();
    let (action, reason, src, dst) = resolve_conflict_choice(&resolution, has_a, has_b)?;
    let selected = action.is_actionable();
    set_item_resolution(
        &conn,
        &plan_id,
        &item_id,
        action,
        reason,
        src,
        dst,
        selected,
        if selected { "high" } else { "normal" },
    )?;
    let summary = get_plan_summary(&conn, &plan_id)?;
    conn.execute(
        "UPDATE sync_plans SET selected_count=?2, total_copy_bytes=?3 WHERE id=?1",
        (
            &plan_id,
            summary.selected_items as i64,
            summary.total_copy_bytes as i64,
        ),
    )?;
    let items = list_plan_items(&conn, &plan_id, None, None, None, 10_000, 0)?;
    items
        .into_iter()
        .find(|i| i.id == item_id)
        .ok_or_else(|| AppError::Internal("Không tải lại được mục plan sau resolve".into()))
}

fn action_from_str(s: &str) -> Option<ActionKind> {
    match s {
        "create_directory" => Some(ActionKind::CreateDirectory),
        "copy_a_to_b" => Some(ActionKind::CopyAToB),
        "copy_b_to_a" => Some(ActionKind::CopyBToA),
        "replace_a_to_b" => Some(ActionKind::ReplaceAToB),
        "replace_b_to_a" => Some(ActionKind::ReplaceBToA),
        "delete_from_a" => Some(ActionKind::DeleteFromA),
        "delete_from_b" => Some(ActionKind::DeleteFromB),
        "rename_in_a" => Some(ActionKind::RenameInA),
        "rename_in_b" => Some(ActionKind::RenameInB),
        "keep_both" => Some(ActionKind::KeepBoth),
        "skip" => Some(ActionKind::Skip),
        "conflict" => Some(ActionKind::Conflict),
        "error" => Some(ActionKind::Error),
        _ => None,
    }
}

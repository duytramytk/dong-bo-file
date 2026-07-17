use crate::database::migrations::now_ms;
use crate::domain::error::AppError;
use crate::domain::ids::EntityId;
use crate::engine::types::{ActionStatus, SyncActionRow, SyncSessionRow};
use crate::planner::types::PlanItem;
use rusqlite::Connection;

/// Tạo phiên đồng bộ ở trạng thái `running`.
pub fn create_session(
    conn: &Connection,
    session_id: &EntityId,
    plan_id: &EntityId,
    profile_id: &EntityId,
    app_version: &str,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO sync_sessions
         (id, profile_id, plan_id, status, started_at, app_version)
         VALUES (?1,?2,?3,'running',?4,?5)",
        (
            session_id.as_str(),
            profile_id.as_str(),
            plan_id.as_str(),
            now_ms(),
            app_version,
        ),
    )?;
    Ok(())
}

/// Cập nhật kết quả cuối cùng của phiên.
#[allow(clippy::too_many_arguments)]
pub fn finalize_session(
    conn: &Connection,
    session_id: &EntityId,
    status: &str,
    processed: i64,
    success: i64,
    failed: i64,
    skipped: i64,
    bytes: i64,
    error_summary: Option<String>,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_sessions SET status=?2, finished_at=?3, processed_items=?4,
            success_items=?5, failed_items=?6, skipped_items=?7, processed_bytes=?8,
            error_summary=?9 WHERE id=?1",
        (
            session_id.as_str(),
            status,
            now_ms(),
            processed,
            success,
            failed,
            skipped,
            bytes,
            error_summary,
        ),
    )?;
    Ok(())
}

/// Đọc bản ghi phiên.
pub fn get_session(conn: &Connection, session_id: &EntityId) -> Result<SyncSessionRow, AppError> {
    let row = conn.query_row(
        "SELECT id, profile_id, plan_id, status, started_at, finished_at,
                processed_items, success_items, failed_items, skipped_items,
                processed_bytes, error_summary, app_version
         FROM sync_sessions WHERE id=?1",
        [session_id.as_str()],
        |row| {
            Ok(SyncSessionRow {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                plan_id: row.get(2)?,
                status: row.get(3)?,
                started_at: row.get(4)?,
                finished_at: row.get(5)?,
                processed_items: row.get(6)?,
                success_items: row.get(7)?,
                failed_items: row.get(8)?,
                skipped_items: row.get(9)?,
                processed_bytes: row.get(10)?,
                error_summary: row.get(11)?,
                app_version: row.get(12)?,
            })
        },
    )?;
    Ok(row)
}

/// Lấy các mục plan được chọn (theo thứ tự thực thi).
pub fn load_selected_plan_items(
    conn: &Connection,
    plan_id: &str,
) -> Result<Vec<PlanItem>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, relative_path, comparison_key, action, reason, source_side,
                destination_side, source_size, destination_size, source_modified_ns,
                destination_modified_ns, source_hash, destination_hash, selected, risk_level, sequence_no
         FROM sync_plan_items WHERE plan_id=?1 AND selected=1 ORDER BY sequence_no",
    )?;
    let rows = stmt.query_map([plan_id], |row| {
        use crate::planner::types::ActionKind;
        use crate::scanner::types::ScanSide;
        let side_from = |s: String| -> Option<ScanSide> {
            match s.as_str() {
                "A" => Some(ScanSide::A),
                "B" => Some(ScanSide::B),
                _ => None,
            }
        };
        Ok(PlanItem {
            id: row.get(0)?,
            plan_id: plan_id.to_string(),
            relative_path: row.get(1)?,
            comparison_key: row.get(2)?,
            action: ActionKind::from_db(&row.get::<_, String>(3)?),
            reason: row.get(4)?,
            source_side: row.get::<_, Option<String>>(5)?.and_then(side_from),
            destination_side: row.get::<_, Option<String>>(6)?.and_then(side_from),
            source_size: row.get(7)?,
            destination_size: row.get(8)?,
            source_modified_ns: row.get(9)?,
            destination_modified_ns: row.get(10)?,
            source_hash: row.get(11)?,
            destination_hash: row.get(12)?,
            selected: row.get::<_, i64>(13)? != 0,
            risk_level: row.get(14)?,
            sequence_no: row.get(15)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Tạo một action row (trạng thái ban đầu).
pub fn insert_action(
    conn: &Connection,
    action_id: &EntityId,
    session_id: &EntityId,
    plan_item_id: &str,
    sequence_no: i64,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO sync_actions
         (id, session_id, plan_item_id, sequence_no, status, started_at)
         VALUES (?1,?2,?3,?4,'pending',?5)",
        (
            action_id.as_str(),
            session_id.as_str(),
            plan_item_id,
            sequence_no,
            now_ms(),
        ),
    )?;
    Ok(())
}

/// Cập nhật kết quả một action.
#[allow(clippy::too_many_arguments)]
pub fn update_action(
    conn: &Connection,
    action_id: &EntityId,
    status: ActionStatus,
    bytes_copied: i64,
    source_hash: Option<String>,
    destination_hash: Option<String>,
    backup_path: Option<String>,
    temp_path: Option<String>,
    destination_path: Option<String>,
    error_code: Option<String>,
    error_message: Option<String>,
    retry_count: i64,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_actions SET status=?2, finished_at=?3, bytes_copied=?4,
            source_hash=?5, destination_hash=?6, backup_path=?7, temp_path=?8,
            destination_path=?9, error_code=?10, error_message=?11, retry_count=?12
         WHERE id=?1",
        (
            action_id.as_str(),
            status.as_db(),
            now_ms(),
            bytes_copied,
            source_hash,
            destination_hash,
            backup_path,
            temp_path,
            destination_path,
            error_code,
            error_message,
            retry_count,
        ),
    )?;
    Ok(())
}

/// Ghi một phase vào recovery journal, kèm đường dẫn để khôi phục sau crash.
#[allow(clippy::too_many_arguments)]
pub fn write_journal(
    conn: &Connection,
    session_id: &EntityId,
    action_id: &EntityId,
    phase: &str,
    original_path: Option<&str>,
    temp_path: Option<&str>,
    backup_path: Option<&str>,
    committed: bool,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO recovery_journal
         (id, session_id, action_id, phase, original_path, temp_path, backup_path,
          committed, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        (
            EntityId::new().as_str(),
            session_id.as_str(),
            action_id.as_str(),
            phase,
            original_path,
            temp_path,
            backup_path,
            committed as i64,
            now_ms(),
            now_ms(),
        ),
    )?;
    Ok(())
}

/// Persist trạng thái trung gian của action tại safe point (07-Safety §5).
/// Chỉ cập nhật đường dẫn khi được cung cấp (COALESCE giữ giá trị cũ).
pub fn record_action_phase(
    conn: &Connection,
    action_id: &EntityId,
    status: ActionStatus,
    destination_path: Option<&str>,
    temp_path: Option<&str>,
    backup_path: Option<&str>,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_actions SET status=?2,
            destination_path=COALESCE(?3, destination_path),
            temp_path=COALESCE(?4, temp_path),
            backup_path=COALESCE(?5, backup_path)
         WHERE id=?1",
        (
            action_id.as_str(),
            status.as_db(),
            destination_path,
            temp_path,
            backup_path,
        ),
    )?;
    Ok(())
}

/// Các phiên còn ở trạng thái `running` (dấu hiệu app bị crash giữa chừng).
pub fn list_running_sessions(conn: &Connection) -> Result<Vec<SyncSessionRow>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, profile_id, plan_id, status, started_at, finished_at,
                processed_items, success_items, failed_items, skipped_items,
                processed_bytes, error_summary, app_version
         FROM sync_sessions WHERE status='running' ORDER BY started_at",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(SyncSessionRow {
            id: row.get(0)?,
            profile_id: row.get(1)?,
            plan_id: row.get(2)?,
            status: row.get(3)?,
            started_at: row.get(4)?,
            finished_at: row.get(5)?,
            processed_items: row.get(6)?,
            success_items: row.get(7)?,
            failed_items: row.get(8)?,
            skipped_items: row.get(9)?,
            processed_bytes: row.get(10)?,
            error_summary: row.get(11)?,
            app_version: row.get(12)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Đánh dấu phiên bị gián đoạn sau khôi phục khởi động (07-Safety §6).
pub fn mark_session_interrupted(
    conn: &Connection,
    session_id: &EntityId,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_sessions SET status='interrupted', finished_at=?2 WHERE id=?1",
        (session_id.as_str(), now_ms()),
    )?;
    Ok(())
}

/// Các phiên `interrupted` kèm tên profile để hiển thị banner khôi phục.
pub fn list_interrupted_sessions(
    conn: &Connection,
) -> Result<Vec<crate::engine::types::RecoverySessionInfo>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.profile_id, s.plan_id, s.status, s.started_at, s.finished_at,
                s.processed_items, s.success_items, s.failed_items, s.skipped_items,
                s.processed_bytes, s.error_summary, s.app_version, p.name
         FROM sync_sessions s JOIN sync_profiles p ON p.id = s.profile_id
         WHERE s.status='interrupted' ORDER BY s.started_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(crate::engine::types::RecoverySessionInfo {
            session: SyncSessionRow {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                plan_id: row.get(2)?,
                status: row.get(3)?,
                started_at: row.get(4)?,
                finished_at: row.get(5)?,
                processed_items: row.get(6)?,
                success_items: row.get(7)?,
                failed_items: row.get(8)?,
                skipped_items: row.get(9)?,
                processed_bytes: row.get(10)?,
                error_summary: row.get(11)?,
                app_version: row.get(12)?,
            },
            profile_name: row.get(13)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Người dùng bỏ qua một phiên gián đoạn: chuyển sang `reviewed` để không hiện
/// lại banner (dữ liệu đã được reconcile an toàn khi khởi động).
pub fn dismiss_interrupted_session(
    conn: &Connection,
    session_id: &EntityId,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_sessions SET status='reviewed' WHERE id=?1 AND status='interrupted'",
        [session_id.as_str()],
    )?;
    Ok(())
}

/// Lấy danh sách action của một phiên (báo cáo).
pub fn list_actions(conn: &Connection, session_id: &str) -> Result<Vec<SyncActionRow>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, session_id, plan_item_id, sequence_no, status, started_at, finished_at,
                source_path, destination_path, temp_path, backup_path, bytes_copied,
                source_hash, destination_hash, error_code, error_message, retry_count
         FROM sync_actions WHERE session_id=?1 ORDER BY sequence_no",
    )?;
    let rows = stmt.query_map([session_id], |row| {
        Ok(SyncActionRow {
            id: row.get(0)?,
            session_id: row.get(1)?,
            plan_item_id: row.get(2)?,
            sequence_no: row.get(3)?,
            status: row.get(4)?,
            started_at: row.get(5)?,
            finished_at: row.get(6)?,
            source_path: row.get(7)?,
            destination_path: row.get(8)?,
            temp_path: row.get(9)?,
            backup_path: row.get(10)?,
            bytes_copied: row.get(11)?,
            source_hash: row.get(12)?,
            destination_hash: row.get(13)?,
            error_code: row.get(14)?,
            error_message: row.get(15)?,
            retry_count: row.get(16)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Lấy lịch sử các phiên đồng bộ của một profile (mới nhất trước).
pub fn list_sessions(conn: &Connection, profile_id: &str) -> Result<Vec<SyncSessionRow>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, profile_id, plan_id, status, started_at, finished_at,
                processed_items, success_items, failed_items, skipped_items,
                processed_bytes, error_summary, app_version
         FROM sync_sessions WHERE profile_id=?1 ORDER BY started_at DESC",
    )?;
    let rows = stmt.query_map([profile_id], |row| {
        Ok(SyncSessionRow {
            id: row.get(0)?,
            profile_id: row.get(1)?,
            plan_id: row.get(2)?,
            status: row.get(3)?,
            started_at: row.get(4)?,
            finished_at: row.get(5)?,
            processed_items: row.get(6)?,
            success_items: row.get(7)?,
            failed_items: row.get(8)?,
            skipped_items: row.get(9)?,
            processed_bytes: row.get(10)?,
            error_summary: row.get(11)?,
            app_version: row.get(12)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

impl ActionStatus {
    pub fn as_db(&self) -> &'static str {
        match self {
            ActionStatus::Pending => "pending",
            ActionStatus::Running => "running",
            ActionStatus::Prepared => "prepared",
            ActionStatus::Copied => "copied",
            ActionStatus::Verified => "verified",
            ActionStatus::Committed => "committed",
            ActionStatus::Failed => "failed",
            ActionStatus::Cancelled => "cancelled",
        }
    }

    pub fn from_db(s: &str) -> ActionStatus {
        match s {
            "running" => ActionStatus::Running,
            "prepared" => ActionStatus::Prepared,
            "copied" => ActionStatus::Copied,
            "verified" => ActionStatus::Verified,
            "committed" => ActionStatus::Committed,
            "failed" => ActionStatus::Failed,
            "cancelled" => ActionStatus::Cancelled,
            _ => ActionStatus::Pending,
        }
    }
}

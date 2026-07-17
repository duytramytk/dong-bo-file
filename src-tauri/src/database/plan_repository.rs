use crate::database::migrations::now_ms;
use crate::domain::error::AppError;
use crate::domain::ids::EntityId;
use crate::planner::types::{ActionKind, PlanItem, PlanRecord, PlanSummary, ScanSide};
use rusqlite::Connection;
use std::collections::HashMap;

/// Tạo plan ở trạng thái `building`.
pub fn create_plan(
    conn: &Connection,
    plan_id: &EntityId,
    scan_id: &EntityId,
    profile_id: &EntityId,
) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO sync_plans (id, scan_id, profile_id, status, created_at, source_revision)
         VALUES (?1,?2,?3,'building',?4,?5)",
        (
            plan_id.as_str(),
            scan_id.as_str(),
            profile_id.as_str(),
            now_ms(),
            scan_id.as_str(),
        ),
    )?;
    Ok(())
}

/// Cập nhật kết quả cuối cùng của plan.
pub fn finalize_plan(
    conn: &Connection,
    plan_id: &EntityId,
    status: &str,
    selected_count: i64,
    total_copy_bytes: i64,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_plans SET status=?2, selected_count=?3, total_copy_bytes=?4 WHERE id=?1",
        (plan_id.as_str(), status, selected_count, total_copy_bytes),
    )?;
    Ok(())
}

/// Đọc bản ghi plan.
pub fn get_plan(conn: &Connection, plan_id: &EntityId) -> Result<PlanRecord, AppError> {
    let row = conn.query_row(
        "SELECT id, scan_id, profile_id, status, created_at, source_revision,
                selected_count, total_copy_bytes
         FROM sync_plans WHERE id=?1",
        [plan_id.as_str()],
        |row| {
            Ok(PlanRecord {
                id: row.get(0)?,
                scan_id: row.get(1)?,
                profile_id: row.get(2)?,
                status: row.get(3)?,
                created_at: row.get(4)?,
                source_revision: row.get(5)?,
                selected_count: row.get(6)?,
                total_copy_bytes: row.get(7)?,
            })
        },
    )?;
    Ok(row)
}

/// Lưu một batch plan item.
pub fn insert_plan_items(conn: &mut Connection, items: &[PlanItem]) -> Result<(), AppError> {
    if items.is_empty() {
        return Ok(());
    }
    let tx = conn.transaction()?;
    for it in items {
        tx.execute(
            "INSERT INTO sync_plan_items
             (id, plan_id, relative_path, comparison_key, action, reason, source_side,
              destination_side, source_size, destination_size, source_modified_ns,
              destination_modified_ns, source_hash, destination_hash, selected, risk_level, sequence_no)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)",
            rusqlite::params![
                it.id.as_str(),
                it.plan_id.as_str(),
                &it.relative_path,
                &it.comparison_key,
                it.action.as_db(),
                &it.reason,
                it.source_side.map(side_to_db),
                it.destination_side.map(side_to_db),
                it.source_size,
                it.destination_size,
                it.source_modified_ns,
                it.destination_modified_ns,
                &it.source_hash,
                &it.destination_hash,
                it.selected as i64,
                &it.risk_level,
                it.sequence_no,
            ],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn side_to_db(s: ScanSide) -> &'static str {
    match s {
        ScanSide::A => "A",
        ScanSide::B => "B",
    }
}

fn side_from_db(s: &str) -> Option<ScanSide> {
    match s {
        "A" => Some(ScanSide::A),
        "B" => Some(ScanSide::B),
        _ => None,
    }
}

/// Đếm số mục plan.
#[allow(dead_code)]
pub fn count_plan_items(conn: &Connection, plan_id: &str) -> Result<u64, AppError> {
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sync_plan_items WHERE plan_id=?1",
        [plan_id],
        |row| row.get(0),
    )?;
    Ok(n.max(0) as u64)
}

/// Lấy danh sách mục plan (phân trang + lọc).
pub fn list_plan_items(
    conn: &Connection,
    plan_id: &str,
    action_filter: Option<ActionKind>,
    risk_filter: Option<&str>,
    only_selected: Option<bool>,
    limit: i64,
    offset: i64,
) -> Result<Vec<PlanItem>, AppError> {
    let mut sql = String::from(
        "SELECT id, relative_path, comparison_key, action, reason, source_side,
                destination_side, source_size, destination_size, source_modified_ns,
                destination_modified_ns, source_hash, destination_hash, selected, risk_level, sequence_no
         FROM sync_plan_items WHERE plan_id=?1",
    );
    let mut params: Vec<String> = vec![plan_id.to_string()];
    if let Some(a) = action_filter {
        sql.push_str(" AND action=?2");
        params.push(a.as_db().to_string());
    }
    if let Some(r) = risk_filter {
        sql.push_str(" AND risk_level=?");
        params.push(r.to_string());
    }
    if let Some(sel) = only_selected {
        sql.push_str(" AND selected=?");
        params.push(if sel { "1" } else { "0" }.to_string());
    }
    sql.push_str(" ORDER BY sequence_no LIMIT ?");
    params.push(limit.to_string());
    sql.push_str(" OFFSET ?");
    params.push(offset.to_string());

    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(rusqlite::params_from_iter(params), |row| {
        Ok(PlanItem {
            id: row.get(0)?,
            plan_id: plan_id.to_string(),
            relative_path: row.get(1)?,
            comparison_key: row.get(2)?,
            action: ActionKind::from_db(&row.get::<_, String>(3)?),
            reason: row.get(4)?,
            source_side: row
                .get::<_, Option<String>>(5)?
                .as_deref()
                .and_then(side_from_db),
            destination_side: row
                .get::<_, Option<String>>(6)?
                .as_deref()
                .and_then(side_from_db),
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

/// Cập nhật trạng thái chọn của một mục plan.
pub fn set_item_selected(
    conn: &Connection,
    plan_id: &str,
    item_id: &str,
    selected: bool,
) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_plan_items SET selected=?1 WHERE id=?2 AND plan_id=?3",
        (selected as i64, item_id, plan_id),
    )?;
    Ok(())
}

/// Ghi đè action sau khi người dùng giải quyết conflict (UI resolve).
#[allow(clippy::too_many_arguments)]
pub fn set_item_resolution(
    conn: &Connection,
    plan_id: &str,
    item_id: &str,
    action: ActionKind,
    reason: &str,
    source_side: Option<ScanSide>,
    destination_side: Option<ScanSide>,
    selected: bool,
    risk_level: &str,
) -> Result<(), AppError> {
    let side_to = |s: Option<ScanSide>| -> Option<&'static str> {
        s.map(|x| match x {
            ScanSide::A => "A",
            ScanSide::B => "B",
        })
    };
    conn.execute(
        "UPDATE sync_plan_items SET action=?1, reason=?2, source_side=?3, destination_side=?4,
         selected=?5, risk_level=?6 WHERE id=?7 AND plan_id=?8",
        (
            action.as_db(),
            reason,
            side_to(source_side),
            side_to(destination_side),
            selected as i64,
            risk_level,
            item_id,
            plan_id,
        ),
    )?;
    Ok(())
}

/// Tính tóm tắt plan (phản ánh cả lựa chọn của người dùng).
pub fn get_plan_summary(conn: &Connection, plan_id: &str) -> Result<PlanSummary, AppError> {
    let mut stmt = conn.prepare(
        "SELECT action, risk_level, COUNT(*),
                SUM(CASE WHEN selected=1 THEN 1 ELSE 0 END),
                SUM(CASE WHEN selected=1 AND action IN
                    ('copy_a_to_b','replace_a_to_b','create_directory',
                     'copy_b_to_a','replace_b_to_a','keep_both')
                 THEN COALESCE(source_size,0) + CASE WHEN action='keep_both'
                      THEN COALESCE(destination_size,0) ELSE 0 END
                 ELSE 0 END)
         FROM sync_plan_items WHERE plan_id=?1 GROUP BY action, risk_level",
    )?;
    let rows = stmt.query_map([plan_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, i64>(4)?,
        ))
    })?;

    let mut by_action: HashMap<String, u64> = HashMap::new();
    let mut by_risk: HashMap<String, u64> = HashMap::new();
    let mut total_items = 0u64;
    let mut selected_items = 0u64;
    let mut total_copy_bytes = 0u64;
    for r in rows {
        let (action, risk, count, selected, copy_bytes) = r?;
        by_action.insert(action, count.max(0) as u64);
        *by_risk.entry(risk).or_insert(0) += count.max(0) as u64;
        total_items += count.max(0) as u64;
        selected_items += selected.max(0) as u64;
        total_copy_bytes += copy_bytes.max(0) as u64;
    }
    Ok(PlanSummary {
        plan_id: plan_id.to_string(),
        total_items,
        selected_items,
        total_copy_bytes,
        by_action,
        by_risk,
    })
}

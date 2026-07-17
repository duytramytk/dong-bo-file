use crate::app_state::default_db_path;
use crate::database::plan_repository::{
    finalize_plan, get_plan, get_plan_summary, insert_plan_items,
};
use crate::database::scan_repository::all_scan_entries;
use crate::database::snapshot_repository::{load_snapshot, SnapshotPair, SnapshotSide};
use crate::domain::error::AppError;
use crate::domain::ids::EntityId;
use crate::domain::policy::{ConflictPolicy, VerifyPolicy};
use crate::domain::sync_mode::SyncMode;
use crate::planner::two_way::{decide_two_way, SideChange, TwoWayAction};
use crate::planner::types::{
    ActionKind, PlanFinishedEvent, PlanItem, PlanProgressEvent, PlanSummary, ScanSide,
};
use crate::scanner::types::{EntryType, ScanEntry};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::Emitter;

/// Kích thước batch ghi DB mỗi lần.
pub const BATCH_SIZE: usize = 1000;

/// Dung sai timestamp khi so sánh (nanoseconds). Bảo vệ khỏi độ phân giải thấp.
const MODIFIED_TOLERANCE_NS: i64 = 2_000_000_000;

/// Quyết định cho một cặp entry.
pub(crate) struct Decision {
    pub(crate) action: ActionKind,
    pub(crate) reason: &'static str,
    pub(crate) risk: &'static str,
    pub(crate) source_side: Option<ScanSide>,
    pub(crate) destination_side: Option<ScanSide>,
    pub(crate) hashes: Option<(String, String)>,
}

fn skip(reason: &'static str) -> Decision {
    Decision {
        action: ActionKind::Skip,
        reason,
        risk: "normal",
        source_side: None,
        destination_side: None,
        hashes: None,
    }
}

fn copy_a_to_b(reason: &'static str) -> Decision {
    Decision {
        action: ActionKind::CopyAToB,
        reason,
        risk: "normal",
        source_side: Some(ScanSide::A),
        destination_side: Some(ScanSide::B),
        hashes: None,
    }
}

fn replace_a_to_b(reason: &'static str) -> Decision {
    Decision {
        action: ActionKind::ReplaceAToB,
        reason,
        risk: "normal",
        source_side: Some(ScanSide::A),
        destination_side: Some(ScanSide::B),
        hashes: None,
    }
}

fn copy_b_to_a(reason: &'static str) -> Decision {
    Decision {
        action: ActionKind::CopyBToA,
        reason,
        risk: "normal",
        source_side: Some(ScanSide::B),
        destination_side: Some(ScanSide::A),
        hashes: None,
    }
}

fn replace_b_to_a(reason: &'static str) -> Decision {
    Decision {
        action: ActionKind::ReplaceBToA,
        reason,
        risk: "normal",
        source_side: Some(ScanSide::B),
        destination_side: Some(ScanSide::A),
        hashes: None,
    }
}

fn delete_from(side: ScanSide, reason: &'static str) -> Decision {
    Decision {
        action: match side {
            ScanSide::A => ActionKind::DeleteFromA,
            ScanSide::B => ActionKind::DeleteFromB,
        },
        reason,
        risk: "high",
        source_side: None,
        destination_side: Some(side),
        hashes: None,
    }
}

fn conflict(reason: &'static str) -> Decision {
    Decision {
        action: ActionKind::Conflict,
        reason,
        risk: "high",
        source_side: None,
        destination_side: None,
        hashes: None,
    }
}

fn create_dir(src: ScanSide, dst: ScanSide, reason: &'static str) -> Decision {
    Decision {
        action: ActionKind::CreateDirectory,
        reason,
        risk: "normal",
        source_side: Some(src),
        destination_side: Some(dst),
        hashes: None,
    }
}

/// So khớp một phía hiện tại với snapshot baseline để suy ra `SideChange`.
fn snapshot_matches(base: &SnapshotSide, cur: &ScanEntry) -> bool {
    let size_eq = base.size == cur.size_bytes;
    let bm = base.modified_ns.unwrap_or(0);
    let cm = cur.modified_ns.unwrap_or(0);
    let mtime_eq = (bm - cm).abs() <= MODIFIED_TOLERANCE_NS;
    size_eq && mtime_eq
}

fn side_change(base: Option<&SnapshotSide>, cur: Option<&ScanEntry>) -> SideChange {
    match (base, cur) {
        (Some(b), Some(c)) => {
            if snapshot_matches(b, c) {
                SideChange::Unchanged
            } else {
                SideChange::Changed
            }
        }
        (None, Some(_)) => SideChange::Created,
        (Some(_), None) => SideChange::Deleted,
        (None, None) => SideChange::NotPresent,
    }
}

/// Chuyển kết quả two-way thuần sang `Decision` của planner.
fn two_way_to_decision(action: TwoWayAction) -> Decision {
    match action {
        TwoWayAction::Skip(r) => skip(r),
        TwoWayAction::ReplaceAToB(r) => replace_a_to_b(r),
        TwoWayAction::ReplaceBToA(r) => replace_b_to_a(r),
        TwoWayAction::CopyAToB(r) => copy_a_to_b(r),
        TwoWayAction::CopyBToA(r) => copy_b_to_a(r),
        TwoWayAction::DeleteFromA(r) => delete_from(ScanSide::A, r),
        TwoWayAction::DeleteFromB(r) => delete_from(ScanSide::B, r),
        TwoWayAction::Conflict(r) => conflict(r),
    }
}

/// Phân loại một cặp entry ở chế độ hai chiều dùng snapshot baseline (06-Sync §8).
fn classify_two_way(
    a: Option<&ScanEntry>,
    b: Option<&ScanEntry>,
    base: Option<&SnapshotPair>,
    cancel: &AtomicBool,
) -> Result<Decision, AppError> {
    // Thư mục: không tự xóa; chỉ tạo phía còn thiếu (an toàn dữ liệu).
    let a_dir = a
        .map(|e| e.entry_type == EntryType::Directory)
        .unwrap_or(false);
    let b_dir = b
        .map(|e| e.entry_type == EntryType::Directory)
        .unwrap_or(false);
    if a_dir || b_dir {
        return Ok(match (a, b) {
            (Some(_), Some(_)) => skip("identical_dir"),
            (Some(_), None) => create_dir(ScanSide::A, ScanSide::B, "only_in_a"),
            (None, Some(_)) => create_dir(ScanSide::B, ScanSide::A, "only_in_b"),
            (None, None) => skip("two_way_both_absent"),
        });
    }

    let base_a = base.and_then(|p| p.a.as_ref());
    let base_b = base.and_then(|p| p.b.as_ref());
    let ca = side_change(base_a, a);
    let cb = side_change(base_b, b);

    // Chỉ tính hash khi cả hai phía cùng có mặt và cùng được coi là đã đổi —
    // đó là lúc cần phân biệt "hội tụ" (bỏ qua) với "xung đột".
    let both_modified = matches!(ca, SideChange::Changed | SideChange::Created)
        && matches!(cb, SideChange::Changed | SideChange::Created);
    let (contents_equal, hashes) = match (a, b) {
        (Some(ae), Some(be)) if both_modified => {
            if ae.size_bytes != be.size_bytes {
                (false, None)
            } else {
                let ha = hash_file(Path::new(&ae.absolute_path), cancel)?;
                let hb = hash_file(Path::new(&be.absolute_path), cancel)?;
                (ha == hb, Some((ha, hb)))
            }
        }
        _ => (false, None),
    };

    let outcome = decide_two_way(ca, cb, contents_equal);
    Ok(Decision {
        hashes,
        ..two_way_to_decision(outcome)
    })
}

/// Tính BLAKE3 streaming của một file (05-Scanning §8). Hủy an toàn.
fn hash_file(path: &Path, cancel: &AtomicBool) -> Result<String, AppError> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Quyết định cho một cặp entry, tính hash có điều kiện (05-Scanning §7).
pub(crate) fn decide_pair(
    a: Option<&ScanEntry>,
    b: Option<&ScanEntry>,
    mode: SyncMode,
    verify: VerifyPolicy,
    conflict_policy: ConflictPolicy,
    cancel: &AtomicBool,
    base: Option<&SnapshotPair>,
) -> Result<Decision, AppError> {
    // Hai chiều dùng snapshot baseline để phát hiện bên nào đổi / bị xóa.
    let raw = if mode == SyncMode::TwoWay {
        classify_two_way(a, b, base, cancel)?
    } else {
        match (a, b) {
            (Some(ae), None) => classify_only_a(ae, mode),
            (None, Some(be)) => classify_only_b(be, mode),
            (Some(ae), Some(be)) => classify_both(ae, be, mode, verify, cancel)?,
            (None, None) => unreachable!("decide_pair gọi với cả hai None"),
        }
    };
    Ok(apply_conflict_policy(raw, conflict_policy, a, b))
}

/// Áp dụng chính sách xung đột profile lên quyết định Conflict (02-User-Flows §5).
fn apply_conflict_policy(
    decision: Decision,
    policy: ConflictPolicy,
    a: Option<&ScanEntry>,
    b: Option<&ScanEntry>,
) -> Decision {
    if decision.action != ActionKind::Conflict {
        return decision;
    }
    match policy {
        ConflictPolicy::AskEveryTime => decision,
        ConflictPolicy::PreferA => resolve_prefer_a(a, b, decision.reason),
        ConflictPolicy::PreferB => resolve_prefer_b(a, b, decision.reason),
        ConflictPolicy::KeepBoth => resolve_keep_both(a, b, decision),
        ConflictPolicy::NewerWins => resolve_newer_wins(a, b, decision),
    }
}

fn resolve_prefer_a(
    a: Option<&ScanEntry>,
    b: Option<&ScanEntry>,
    _reason: &'static str,
) -> Decision {
    match (a, b) {
        (Some(_), Some(_)) => replace_a_to_b("conflict_prefer_a"),
        (Some(_), None) => copy_a_to_b("conflict_prefer_a"),
        (None, Some(_)) => delete_from(ScanSide::B, "conflict_prefer_a"),
        (None, None) => skip("conflict_prefer_a_empty"),
    }
}

fn resolve_prefer_b(
    a: Option<&ScanEntry>,
    b: Option<&ScanEntry>,
    _reason: &'static str,
) -> Decision {
    match (a, b) {
        (Some(_), Some(_)) => replace_b_to_a("conflict_prefer_b"),
        (None, Some(_)) => copy_b_to_a("conflict_prefer_b"),
        (Some(_), None) => delete_from(ScanSide::A, "conflict_prefer_b"),
        (None, None) => skip("conflict_prefer_b_empty"),
    }
}

fn resolve_keep_both(a: Option<&ScanEntry>, b: Option<&ScanEntry>, original: Decision) -> Decision {
    // KeepBoth chỉ rõ ràng khi cả hai file còn tồn tại (06-Sync §9).
    match (a, b) {
        (Some(_), Some(_)) => Decision {
            action: ActionKind::KeepBoth,
            reason: "conflict_keep_both",
            risk: "high",
            source_side: Some(ScanSide::A),
            destination_side: Some(ScanSide::B),
            hashes: None,
        },
        // Xung đột xóa/sửa: giữ bản còn lại thay vì tạo file ảo.
        (Some(_), None) => copy_a_to_b("conflict_keep_surviving_a"),
        (None, Some(_)) => copy_b_to_a("conflict_keep_surviving_b"),
        (None, None) => original,
    }
}

fn resolve_newer_wins(
    a: Option<&ScanEntry>,
    b: Option<&ScanEntry>,
    original: Decision,
) -> Decision {
    match (a, b) {
        (Some(ae), Some(be)) => {
            let ma = ae.modified_ns.unwrap_or(0);
            let mb = be.modified_ns.unwrap_or(0);
            if ma >= mb {
                replace_a_to_b("conflict_newer_wins_a")
            } else {
                replace_b_to_a("conflict_newer_wins_b")
            }
        }
        (Some(_), None) => copy_a_to_b("conflict_newer_wins_a"),
        (None, Some(_)) => copy_b_to_a("conflict_newer_wins_b"),
        (None, None) => original,
    }
}

/// Kết quả map UI resolve → action executable.
pub type ConflictResolution = (ActionKind, &'static str, Option<ScanSide>, Option<ScanSide>);

/// Map lựa chọn UI sang action cụ thể (conflict → executable).
pub fn resolve_conflict_choice(
    choice: &str,
    has_a: bool,
    has_b: bool,
) -> Result<ConflictResolution, AppError> {
    match choice {
        "prefer_a" => Ok(match (has_a, has_b) {
            (true, true) => (
                ActionKind::ReplaceAToB,
                "conflict_prefer_a",
                Some(ScanSide::A),
                Some(ScanSide::B),
            ),
            (true, false) => (
                ActionKind::CopyAToB,
                "conflict_prefer_a",
                Some(ScanSide::A),
                Some(ScanSide::B),
            ),
            (false, true) => (
                ActionKind::DeleteFromB,
                "conflict_prefer_a",
                None,
                Some(ScanSide::B),
            ),
            (false, false) => (ActionKind::Skip, "conflict_prefer_a_empty", None, None),
        }),
        "prefer_b" => Ok(match (has_a, has_b) {
            (true, true) => (
                ActionKind::ReplaceBToA,
                "conflict_prefer_b",
                Some(ScanSide::B),
                Some(ScanSide::A),
            ),
            (false, true) => (
                ActionKind::CopyBToA,
                "conflict_prefer_b",
                Some(ScanSide::B),
                Some(ScanSide::A),
            ),
            (true, false) => (
                ActionKind::DeleteFromA,
                "conflict_prefer_b",
                None,
                Some(ScanSide::A),
            ),
            (false, false) => (ActionKind::Skip, "conflict_prefer_b_empty", None, None),
        }),
        "keep_both" => Ok(match (has_a, has_b) {
            (true, true) => (
                ActionKind::KeepBoth,
                "conflict_keep_both",
                Some(ScanSide::A),
                Some(ScanSide::B),
            ),
            (true, false) => (
                ActionKind::CopyAToB,
                "conflict_keep_surviving_a",
                Some(ScanSide::A),
                Some(ScanSide::B),
            ),
            (false, true) => (
                ActionKind::CopyBToA,
                "conflict_keep_surviving_b",
                Some(ScanSide::B),
                Some(ScanSide::A),
            ),
            (false, false) => (ActionKind::Skip, "conflict_keep_both_empty", None, None),
        }),
        "skip" => Ok((ActionKind::Skip, "conflict_skipped_by_user", None, None)),
        other => Err(AppError::Internal(format!(
            "lựa chọn xung đột không hợp lệ: {other}"
        ))),
    }
}

fn classify_only_a(a: &ScanEntry, mode: SyncMode) -> Decision {
    if a.entry_type == EntryType::Directory {
        return match mode {
            SyncMode::VerifyOnly => skip("only_in_a_verify"),
            _ => Decision {
                action: ActionKind::CreateDirectory,
                reason: "only_in_a",
                risk: "normal",
                source_side: Some(ScanSide::A),
                destination_side: Some(ScanSide::B),
                hashes: None,
            },
        };
    }
    match mode {
        SyncMode::VerifyOnly => skip("only_in_a_verify"),
        _ => copy_a_to_b("only_in_a"),
    }
}

fn classify_only_b(b: &ScanEntry, mode: SyncMode) -> Decision {
    if b.entry_type == EntryType::Directory {
        return match mode {
            SyncMode::MirrorAToB => Decision {
                action: ActionKind::DeleteFromB,
                reason: "mirror_delete",
                risk: "high",
                source_side: None,
                destination_side: Some(ScanSide::B),
                hashes: None,
            },
            SyncMode::TwoWay => Decision {
                action: ActionKind::CreateDirectory,
                reason: "only_in_b",
                risk: "normal",
                source_side: Some(ScanSide::B),
                destination_side: Some(ScanSide::A),
                hashes: None,
            },
            _ => skip("only_in_b_keep"),
        };
    }
    match mode {
        SyncMode::UpdateAToB | SyncMode::CopyMissingOnly | SyncMode::VerifyOnly => {
            skip("only_in_b_keep")
        }
        SyncMode::MirrorAToB => Decision {
            action: ActionKind::DeleteFromB,
            reason: "mirror_delete",
            risk: "high",
            source_side: None,
            destination_side: Some(ScanSide::B),
            hashes: None,
        },
        SyncMode::TwoWay => copy_b_to_a("only_in_b"),
    }
}

fn classify_both(
    a: &ScanEntry,
    b: &ScanEntry,
    mode: SyncMode,
    verify: VerifyPolicy,
    cancel: &AtomicBool,
) -> Result<Decision, AppError> {
    // Xung đột kiểu (file vs thư mục).
    if a.entry_type != b.entry_type {
        return Ok(Decision {
            action: ActionKind::Conflict,
            reason: "type_conflict",
            risk: "high",
            source_side: None,
            destination_side: None,
            hashes: None,
        });
    }
    if a.entry_type == EntryType::Directory {
        return Ok(skip("identical_dir"));
    }

    let a_size = a.size_bytes;
    let b_size = b.size_bytes;
    let same_size = a_size == b_size;
    let a_mod = a.modified_ns.unwrap_or(0);
    let b_mod = b.modified_ns.unwrap_or(0);
    let modified_equal = (a_mod - b_mod).abs() <= MODIFIED_TOLERANCE_NS;
    let need_hash = !same_size || !modified_equal || verify == VerifyPolicy::Hash;

    let hashes = if need_hash {
        let ha = hash_file(Path::new(&a.absolute_path), cancel)?;
        let hb = hash_file(Path::new(&b.absolute_path), cancel)?;
        Some((ha, hb))
    } else {
        None
    };

    let content_differs = if !same_size {
        true
    } else if modified_equal && verify != VerifyPolicy::Hash {
        false
    } else {
        match &hashes {
            Some((ha, hb)) => ha != hb,
            None => true,
        }
    };

    if !content_differs {
        return Ok(if verify == VerifyPolicy::Hash {
            skip("content_identical_hash")
        } else {
            skip("identical")
        });
    }

    let a_newer = a_mod > b_mod + MODIFIED_TOLERANCE_NS;
    let b_newer = b_mod > a_mod + MODIFIED_TOLERANCE_NS;

    let decision = match mode {
        SyncMode::UpdateAToB => {
            if a_newer {
                replace_a_to_b("a_newer")
            } else {
                skip("b_newer_keep")
            }
        }
        SyncMode::CopyMissingOnly => skip("exists_differs"),
        SyncMode::MirrorAToB => replace_a_to_b("mirror_replace"),
        SyncMode::VerifyOnly => skip("differs_verify"),
        SyncMode::TwoWay => {
            if a_newer {
                replace_a_to_b("two_way_a_newer")
            } else if b_newer {
                copy_b_to_a("two_way_b_newer")
            } else {
                Decision {
                    action: ActionKind::Conflict,
                    reason: "conflict_both_changed",
                    risk: "high",
                    source_side: None,
                    destination_side: None,
                    hashes: None,
                }
            }
        }
    };
    // Gắn hash để plan lưu lại (phục vụ verify sau copy).
    Ok(Decision { hashes, ..decision })
}

/// Tạo plan từ kết quả quét: ghép cặp, so sánh, sinh mục plan, persist, finalize.
#[allow(clippy::too_many_arguments)]
pub fn build_plan(
    app: &tauri::AppHandle,
    plan_id: &str,
    scan_id: &str,
    mode: SyncMode,
    verify: VerifyPolicy,
    conflict_policy: ConflictPolicy,
    cancel: Arc<AtomicBool>,
    started: Instant,
) -> Result<PlanSummary, AppError> {
    let mut conn = crate::database::connection::open_database(&default_db_path())?;
    let entries = all_scan_entries(&conn, scan_id)?;

    // Two-way cần snapshot baseline của lần đồng bộ thành công trước (06-Sync §8).
    let baseline: HashMap<String, SnapshotPair> = if mode == SyncMode::TwoWay {
        let profile_id = get_plan(&conn, &EntityId::from_string(plan_id))?.profile_id;
        load_snapshot(&conn, &profile_id)?
    } else {
        HashMap::new()
    };

    let mut map: HashMap<String, (Option<ScanEntry>, Option<ScanEntry>)> = HashMap::new();
    for e in entries {
        let key = e.comparison_key.clone();
        let slot = map.entry(key).or_insert((None, None));
        match e.side {
            ScanSide::A => slot.0 = Some(e),
            ScanSide::B => slot.1 = Some(e),
        }
    }

    let mut keys: Vec<String> = map.keys().cloned().collect();
    keys.sort();

    let mut batch: Vec<PlanItem> = Vec::with_capacity(BATCH_SIZE);
    let mut selected_items: u64 = 0;
    let mut total_copy_bytes: u64 = 0;
    let mut processed: u64 = 0;

    for (idx, key) in keys.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let (a, b) = &map[key];
        let decision = decide_pair(
            a.as_ref(),
            b.as_ref(),
            mode,
            verify,
            conflict_policy,
            &cancel,
            baseline.get(key),
        )?;

        // Luôn lưu size/mtime theo entry A/B (kể cả Conflict) để UI resolve suy ra has_a/has_b.
        let source_size = match decision.source_side {
            Some(ScanSide::A) => a.as_ref().and_then(|e| e.size_bytes),
            Some(ScanSide::B) => b.as_ref().and_then(|e| e.size_bytes),
            None => a.as_ref().and_then(|e| e.size_bytes),
        };
        let dest_size = match decision.destination_side {
            Some(ScanSide::A) => a.as_ref().and_then(|e| e.size_bytes),
            Some(ScanSide::B) => b.as_ref().and_then(|e| e.size_bytes),
            None => b.as_ref().and_then(|e| e.size_bytes),
        };

        let (src_hash, dst_hash) = match &decision.hashes {
            Some((ha, hb)) => (Some(ha.clone()), Some(hb.clone())),
            None => (None, None),
        };

        let selected = decision.action.is_actionable();
        if selected {
            selected_items += 1;
            total_copy_bytes += source_size.unwrap_or(0).max(0) as u64;
        }

        let item = PlanItem {
            id: EntityId::new().to_string(),
            plan_id: plan_id.to_string(),
            relative_path: a
                .as_ref()
                .or(b.as_ref())
                .map(|e| e.relative_path.clone())
                .unwrap_or_else(|| key.clone()),
            comparison_key: key.clone(),
            action: decision.action,
            reason: decision.reason.to_string(),
            source_side: decision.source_side,
            destination_side: decision.destination_side,
            source_size,
            destination_size: dest_size,
            source_modified_ns: a.as_ref().and_then(|e| e.modified_ns),
            destination_modified_ns: b.as_ref().and_then(|e| e.modified_ns),
            source_hash: src_hash,
            destination_hash: dst_hash,
            selected,
            risk_level: decision.risk.to_string(),
            sequence_no: idx as i64 + 1,
        };
        batch.push(item);

        if batch.len() >= BATCH_SIZE {
            insert_plan_items(&mut conn, &batch)?;
            batch.clear();
            processed += BATCH_SIZE as u64;
            let _ = app.emit(
                "plan-progress",
                PlanProgressEvent {
                    plan_id: plan_id.to_string(),
                    items_processed: processed,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                },
            );
        }
    }

    if !batch.is_empty() {
        insert_plan_items(&mut conn, &batch)?;
        processed += batch.len() as u64;
    }

    finalize_plan(
        &conn,
        &EntityId::from_string(plan_id),
        "ready",
        selected_items as i64,
        total_copy_bytes as i64,
    )?;

    let _ = app.emit(
        "plan-progress",
        PlanProgressEvent {
            plan_id: plan_id.to_string(),
            items_processed: processed,
            elapsed_ms: started.elapsed().as_millis() as u64,
        },
    );

    get_plan_summary(&conn, plan_id)
}

/// Chạy build_plan và phát sự kiện kết thúc (dùng trong background task).
#[allow(clippy::too_many_arguments)]
pub fn run_plan(
    app: &tauri::AppHandle,
    plan_id: &str,
    scan_id: &str,
    mode: SyncMode,
    verify: VerifyPolicy,
    conflict_policy: ConflictPolicy,
    cancel: Arc<AtomicBool>,
    started: Instant,
) {
    let result = build_plan(
        app,
        plan_id,
        scan_id,
        mode,
        verify,
        conflict_policy,
        cancel,
        started,
    );
    let duration = started.elapsed().as_millis() as u64;
    match result {
        Ok(summary) => {
            let _ = app.emit(
                "plan-finished",
                PlanFinishedEvent {
                    plan_id: plan_id.to_string(),
                    status: "ready".to_string(),
                    total_items: summary.total_items,
                    selected_items: summary.selected_items,
                    total_copy_bytes: summary.total_copy_bytes,
                    duration_ms: duration,
                    error_message: None,
                },
            );
        }
        Err(AppError::Cancelled) => {
            let _ = app.emit(
                "plan-finished",
                PlanFinishedEvent {
                    plan_id: plan_id.to_string(),
                    status: "cancelled".to_string(),
                    total_items: 0,
                    selected_items: 0,
                    total_copy_bytes: 0,
                    duration_ms: duration,
                    error_message: None,
                },
            );
        }
        Err(e) => {
            let _ = app.emit(
                "plan-finished",
                PlanFinishedEvent {
                    plan_id: plan_id.to_string(),
                    status: "failed".to_string(),
                    total_items: 0,
                    selected_items: 0,
                    total_copy_bytes: 0,
                    duration_ms: duration,
                    error_message: Some(e.to_string()),
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::policy::VerifyPolicy;
    use crate::domain::sync_mode::SyncMode;
    use crate::scanner::types::{EntryType, ScanEntry, ScanSide};
    use std::fs;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn entry(
        side: ScanSide,
        path: &std::path::Path,
        content: &[u8],
        mtime: SystemTime,
    ) -> ScanEntry {
        fs::write(path, content).unwrap();
        let f = fs::File::open(path).unwrap();
        let _ = f.set_modified(mtime);
        let ns = mtime
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as i64)
            .unwrap_or(0);
        ScanEntry {
            side,
            relative_path: "x.txt".into(),
            comparison_key: "x.txt".into(),
            absolute_path: path.to_string_lossy().into_owned(),
            entry_type: EntryType::RegularFile,
            size_bytes: Some(content.len() as i64),
            modified_ns: Some(ns),
            created_ns: Some(ns),
            readable: true,
            error_code: None,
        }
    }

    fn root() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("foldersync_plan_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn only_a_copies_to_b() {
        let r = root();
        let p = r.join("a.txt");
        let ae = entry(ScanSide::A, &p, b"hi", SystemTime::now());
        let cancel = AtomicBool::new(false);
        let d = decide_pair(
            Some(&ae),
            None,
            SyncMode::UpdateAToB,
            VerifyPolicy::Size,
            ConflictPolicy::AskEveryTime,
            &cancel,
            None,
        )
        .unwrap();
        assert_eq!(d.action, ActionKind::CopyAToB);
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn only_b_kept_in_update_mode() {
        let r = root();
        let p = r.join("b.txt");
        let be = entry(ScanSide::B, &p, b"hi", SystemTime::now());
        let cancel = AtomicBool::new(false);
        let d = decide_pair(
            None,
            Some(&be),
            SyncMode::UpdateAToB,
            VerifyPolicy::Size,
            ConflictPolicy::AskEveryTime,
            &cancel,
            None,
        )
        .unwrap();
        assert_eq!(d.action, ActionKind::Skip);
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn identical_content_with_different_mtime_skips() {
        let r = root();
        let pa = r.join("a.txt");
        let pb = r.join("b.txt");
        let now = SystemTime::now();
        let ae = entry(ScanSide::A, &pa, b"same", now - Duration::from_secs(10));
        let be = entry(ScanSide::B, &pb, b"same", now - Duration::from_secs(5));
        let cancel = AtomicBool::new(false);
        // VerifyPolicy::Hash buộc tính hash -> nội dung giống => content_identical_hash.
        let d = decide_pair(
            Some(&ae),
            Some(&be),
            SyncMode::UpdateAToB,
            VerifyPolicy::Hash,
            ConflictPolicy::AskEveryTime,
            &cancel,
            None,
        )
        .unwrap();
        assert_eq!(d.action, ActionKind::Skip);
        assert_eq!(d.reason, "content_identical_hash");
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn different_size_mirror_replaces() {
        let r = root();
        let pa = r.join("a.txt");
        let pb = r.join("b.txt");
        let now = SystemTime::now();
        let ae = entry(ScanSide::A, &pa, b"hello", now);
        let be = entry(ScanSide::B, &pb, b"hello!!", now);
        let cancel = AtomicBool::new(false);
        let d = decide_pair(
            Some(&ae),
            Some(&be),
            SyncMode::MirrorAToB,
            VerifyPolicy::Size,
            ConflictPolicy::AskEveryTime,
            &cancel,
            None,
        )
        .unwrap();
        assert_eq!(d.action, ActionKind::ReplaceAToB);
        fs::remove_dir_all(&r).unwrap();
    }

    fn snap_side(
        size: i64,
        mtime: SystemTime,
    ) -> crate::database::snapshot_repository::SnapshotSide {
        let ns = mtime
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as i64)
            .unwrap_or(0);
        crate::database::snapshot_repository::SnapshotSide {
            size: Some(size),
            modified_ns: Some(ns),
            hash: None,
        }
    }

    #[test]
    fn two_way_both_unchanged_skips() {
        let r = root();
        let t = SystemTime::now();
        let ae = entry(ScanSide::A, &r.join("a.txt"), b"hi", t);
        let be = entry(ScanSide::B, &r.join("b.txt"), b"hi", t);
        let base = SnapshotPair {
            relative_path: "x.txt".into(),
            a: Some(snap_side(2, t)),
            b: Some(snap_side(2, t)),
        };
        let cancel = AtomicBool::new(false);
        let d = classify_two_way(Some(&ae), Some(&be), Some(&base), &cancel).unwrap();
        assert_eq!(d.action, ActionKind::Skip);
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn two_way_a_changed_propagates_to_b() {
        let r = root();
        let t = SystemTime::now();
        // Baseline có A cỡ 2 byte; A hiện tại 5 byte (đã đổi), B không đổi.
        let ae = entry(
            ScanSide::A,
            &r.join("a.txt"),
            b"hello",
            t + Duration::from_secs(30),
        );
        let be = entry(ScanSide::B, &r.join("b.txt"), b"hi", t);
        let base = SnapshotPair {
            relative_path: "x.txt".into(),
            a: Some(snap_side(2, t)),
            b: Some(snap_side(2, t)),
        };
        let cancel = AtomicBool::new(false);
        let d = classify_two_way(Some(&ae), Some(&be), Some(&base), &cancel).unwrap();
        assert_eq!(d.action, ActionKind::ReplaceAToB);
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn two_way_delete_propagates_when_other_side_unchanged() {
        let r = root();
        let t = SystemTime::now();
        // A bị xóa (có trong baseline, vắng hiện tại); B không đổi -> xóa lan sang B.
        let be = entry(ScanSide::B, &r.join("b.txt"), b"hi", t);
        let base = SnapshotPair {
            relative_path: "x.txt".into(),
            a: Some(snap_side(2, t)),
            b: Some(snap_side(2, t)),
        };
        let cancel = AtomicBool::new(false);
        let d = classify_two_way(None, Some(&be), Some(&base), &cancel).unwrap();
        assert_eq!(d.action, ActionKind::DeleteFromB);
        assert_eq!(d.risk, "high");
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn two_way_delete_vs_edit_is_conflict() {
        let r = root();
        let t = SystemTime::now();
        // A bị xóa; B đã sửa (khác baseline) -> xung đột, không tự xử lý.
        let be = entry(
            ScanSide::B,
            &r.join("b.txt"),
            b"changed",
            t + Duration::from_secs(30),
        );
        let base = SnapshotPair {
            relative_path: "x.txt".into(),
            a: Some(snap_side(2, t)),
            b: Some(snap_side(2, t)),
        };
        let cancel = AtomicBool::new(false);
        let d = classify_two_way(None, Some(&be), Some(&base), &cancel).unwrap();
        assert_eq!(d.action, ActionKind::Conflict);
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn two_way_both_new_identical_skips() {
        let r = root();
        let t = SystemTime::now();
        // Không có baseline; cả hai phía mới tạo với nội dung giống nhau -> hội tụ.
        let ae = entry(ScanSide::A, &r.join("a.txt"), b"same", t);
        let be = entry(ScanSide::B, &r.join("b.txt"), b"same", t);
        let cancel = AtomicBool::new(false);
        let d = classify_two_way(Some(&ae), Some(&be), None, &cancel).unwrap();
        assert_eq!(d.action, ActionKind::Skip);
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn two_way_both_new_differing_is_conflict() {
        let r = root();
        let t = SystemTime::now();
        // Không baseline; hai phía mới tạo nội dung khác nhau -> xung đột.
        let ae = entry(ScanSide::A, &r.join("a.txt"), b"aaa", t);
        let be = entry(ScanSide::B, &r.join("b.txt"), b"bbbb", t);
        let cancel = AtomicBool::new(false);
        let d = classify_two_way(Some(&ae), Some(&be), None, &cancel).unwrap();
        assert_eq!(d.action, ActionKind::Conflict);
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn conflict_policy_prefer_a_and_keep_both() {
        let r = root();
        let t = SystemTime::now();
        let ae = entry(ScanSide::A, &r.join("a.txt"), b"aaa", t);
        let be = entry(ScanSide::B, &r.join("b.txt"), b"bbbb", t);
        let cancel = AtomicBool::new(false);
        let d = decide_pair(
            Some(&ae),
            Some(&be),
            SyncMode::TwoWay,
            VerifyPolicy::Size,
            ConflictPolicy::PreferA,
            &cancel,
            None,
        )
        .unwrap();
        assert_eq!(d.action, ActionKind::ReplaceAToB);
        let d2 = decide_pair(
            Some(&ae),
            Some(&be),
            SyncMode::TwoWay,
            VerifyPolicy::Size,
            ConflictPolicy::KeepBoth,
            &cancel,
            None,
        )
        .unwrap();
        assert_eq!(d2.action, ActionKind::KeepBoth);
        assert!(d2.action.is_actionable());
        fs::remove_dir_all(&r).unwrap();
    }

    #[test]
    fn resolve_conflict_choice_maps_ui() {
        let (a, r, s, d) = resolve_conflict_choice("prefer_a", true, true).unwrap();
        assert_eq!(a, ActionKind::ReplaceAToB);
        assert_eq!(r, "conflict_prefer_a");
        assert_eq!(s, Some(ScanSide::A));
        assert_eq!(d, Some(ScanSide::B));
        let (a, _, _, _) = resolve_conflict_choice("keep_both", true, true).unwrap();
        assert_eq!(a, ActionKind::KeepBoth);
        let (a, _, _, _) = resolve_conflict_choice("skip", true, true).unwrap();
        assert_eq!(a, ActionKind::Skip);
    }
}

use crate::app_state::default_db_path;
use crate::database::connection::open_database;
use crate::database::plan_repository::get_plan;
use crate::database::profile_repository::{get_profile, mark_profile_success};
use crate::database::scan_repository::all_scan_entries;
use crate::database::snapshot_repository::save_snapshot;
use crate::database::sync_repository::{
    create_session, finalize_session, get_session, insert_action, list_actions,
    list_running_sessions, load_selected_plan_items, mark_session_interrupted, record_action_phase,
    update_action, write_journal,
};
use crate::domain::error::AppError;
use crate::domain::ids::EntityId;
use crate::domain::policy::VerifyPolicy;
use crate::domain::sync_mode::SyncMode;
use crate::engine::types::{
    ActionStatus, RollbackFinishedEvent, RollbackProgressEvent, SyncActionRow, SyncFinishedEvent,
    SyncProgressEvent, SyncStartResult,
};
use crate::planner::types::{ActionKind, PlanItem, ScanSide};
use crate::scanner::types::{EntryType, ScanEntry};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::Emitter;

/// Buffer copy (06-Sync §6).
const BUFFER_SIZE: usize = 1 << 20;

pub(crate) struct ExecResult {
    pub(crate) bytes: u64,
    pub(crate) backup_path: Option<String>,
    pub(crate) dest_hash: Option<String>,
    /// Chỉ Some khi action thực sự thay đổi đích (tạo/ghi đè/xóa). Rollback
    /// dựa vào đây; để None cho các action không đụng đến đích (Skip/noop)
    /// nhằm tránh xóa nhầm dữ liệu người dùng khi khôi phục (07-Safety §5).
    pub(crate) destination_path: Option<String>,
}

impl ExecResult {
    fn noop() -> Self {
        ExecResult {
            bytes: 0,
            backup_path: None,
            dest_hash: None,
            destination_path: None,
        }
    }
}

/// Điểm an toàn (safe point) trong lúc ghi, dùng để persist trạng thái phục vụ
/// khôi phục sau sự cố (07-Safety §5). Callback được gọi *trước* thao tác nguy
/// hiểm kế tiếp để DB luôn biết temp/backup đang tồn tại nếu app crash.
pub(crate) enum SafePoint<'a> {
    /// Temp đã được tạo cạnh đích, trước khi copy/rename. Lưu lại để dọn temp
    /// mồ côi nếu crash giữa chừng.
    TempCreated { dest: &'a Path, temp: &'a Path },
    /// Đích cũ đã được chuyển sang backup (trước khi ghi đè/xóa). Lưu lại để
    /// có thể khôi phục nếu đích bị mất sau crash.
    BackupCreated { dest: &'a Path, backup: &'a Path },
}

type SafeSink<'a> = &'a mut dyn FnMut(SafePoint);

/// Kết quả đối chiếu & dọn dẹp khi khôi phục sau gián đoạn (07-Safety §6).
#[derive(Debug, Default, Clone)]
pub struct RecoveryReport {
    pub sessions_interrupted: u64,
    pub temp_cleaned: u64,
    pub restored: u64,
    pub needs_attention: u64,
}

fn root_for<'a>(side: ScanSide, a: &'a str, b: &'a str) -> &'a Path {
    match side {
        ScanSide::A => Path::new(a),
        ScanSide::B => Path::new(b),
    }
}

fn internal_backup_dir(root: &Path) -> PathBuf {
    root.join(".foldersync").join("backup")
}

/// Lưu snapshot baseline sau một phiên hai chiều thành công (06-Sync §8).
/// Stat lại đĩa để phản ánh trạng thái đã hội tụ (sau khi copy/replace),
/// tránh việc so sánh với trạng thái phân kỳ cũ gây đồng bộ thừa lần sau.
fn save_two_way_snapshot(
    conn: &rusqlite::Connection,
    plan_id: &str,
    folder_a: &str,
    folder_b: &str,
) -> Result<(), AppError> {
    let plan = get_plan(conn, &EntityId::from_string(plan_id))?;
    let profile = get_profile(conn, &EntityId::from_string(&plan.profile_id))?;
    if profile.sync_mode != SyncMode::TwoWay {
        return Ok(());
    }
    let entries = all_scan_entries(conn, &plan.scan_id)?;
    let mut rels: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for e in &entries {
        rels.entry(e.comparison_key.clone())
            .or_insert_with(|| e.relative_path.clone());
    }
    let mut fresh: Vec<ScanEntry> = Vec::new();
    for (key, rel) in &rels {
        for side in [ScanSide::A, ScanSide::B] {
            let path = root_for(side, folder_a, folder_b).join(rel);
            if let Ok(meta) = std::fs::symlink_metadata(&path) {
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos() as i64);
                fresh.push(ScanEntry {
                    side,
                    relative_path: rel.clone(),
                    comparison_key: key.clone(),
                    absolute_path: path.to_string_lossy().into_owned(),
                    entry_type: if meta.is_dir() {
                        EntryType::Directory
                    } else {
                        EntryType::RegularFile
                    },
                    size_bytes: Some(meta.len() as i64),
                    modified_ns: mtime,
                    created_ns: mtime,
                    readable: true,
                    error_code: None,
                });
            }
        }
    }
    let mut wconn = open_database(&default_db_path())?;
    save_snapshot(&mut wconn, &plan.profile_id, &fresh)?;
    Ok(())
}

/// Tổng số byte sẽ ghi cho từng phía (A, B) từ các mục plan đã chọn — phục vụ
/// kiểm tra dung lượng đĩa trước khi chạy (07-Safety §9). Chỉ tính action ghi
/// dữ liệu mới (copy/replace); tạo thư mục/xóa/skip xem như 0.
pub fn required_bytes_by_side(items: &[PlanItem]) -> (u64, u64) {
    let mut a = 0u64;
    let mut b = 0u64;
    for it in items {
        let writes = matches!(
            it.action,
            ActionKind::CopyAToB
                | ActionKind::CopyBToA
                | ActionKind::ReplaceAToB
                | ActionKind::ReplaceBToA
        );
        if !writes {
            continue;
        }
        let sz = it.source_size.unwrap_or(0).max(0) as u64;
        match it.destination_side {
            Some(ScanSide::A) => a += sz,
            Some(ScanSide::B) => b += sz,
            None => {}
        }
    }
    (a, b)
}

/// Tính BLAKE3 streaming của một file (dùng cho verify).
fn hash_file(path: &Path, cancel: &AtomicBool) -> Result<String, AppError> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; BUFFER_SIZE];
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

/// Kiểm tra nguồn chưa bị thay đổi so với plan (06-Sync §4, PlanStale).
fn stale_check(path: &Path, planned_size: Option<i64>) -> Result<(), AppError> {
    let meta = std::fs::symlink_metadata(path).map_err(|_| AppError::PlanStale)?;
    if let Some(ps) = planned_size {
        if meta.len() != ps.max(0) as u64 {
            return Err(AppError::PlanStale);
        }
    }
    Ok(())
}

/// Copy streaming có cancel check.
fn stream_copy(source: &Path, temp: &Path, cancel: &AtomicBool) -> Result<u64, AppError> {
    let mut src = std::fs::File::open(source)?;
    let mut dst = std::fs::File::create(temp)?;
    let mut buf = vec![0u8; BUFFER_SIZE];
    let mut total: u64 = 0;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Cancelled);
        }
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n])?;
        total += n as u64;
    }
    dst.flush()?;
    Ok(total)
}

/// Xác minh sau copy (01-Product-Requirements §5.4).
fn verify_copy(
    source: &Path,
    temp: &Path,
    verify: VerifyPolicy,
    cancel: &AtomicBool,
) -> Result<(), AppError> {
    match verify {
        VerifyPolicy::None => Ok(()),
        VerifyPolicy::Size => {
            let s = std::fs::symlink_metadata(source)?.len();
            let t = std::fs::symlink_metadata(temp)?.len();
            if s != t {
                Err(AppError::VerificationFailed(format!(
                    "kích thước không khớp: nguồn {s} ≠ đích {t}"
                )))
            } else {
                Ok(())
            }
        }
        VerifyPolicy::Hash => {
            let hs = hash_file(source, cancel)?;
            let ht = hash_file(temp, cancel)?;
            if hs != ht {
                Err(AppError::VerificationFailed(
                    "mã băm không khớp sau copy".into(),
                ))
            } else {
                Ok(())
            }
        }
    }
}

/// Copy an toàn theo thứ tự chuẩn an toàn dữ liệu (07-Safety §2):
/// temp cạnh đích → verify → backup đích cũ → atomic rename. Sao lưu đích cũ
/// chỉ diễn ra *sau* khi temp đã verify để tránh cửa sổ đích biến mất khi crash.
fn safe_copy(
    source: &Path,
    dest: &Path,
    verify: VerifyPolicy,
    cancel: &AtomicBool,
    backup_dir: Option<&Path>,
    on: SafeSink,
) -> Result<ExecResult, AppError> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file_name = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    let temp = dest.parent().unwrap().join(format!(
        ".{file_name}.foldersync.{}.tmp",
        uuid::Uuid::new_v4()
    ));

    // Persist temp trước khi copy để crash giữa chừng vẫn dọn được temp mồ côi.
    on(SafePoint::TempCreated { dest, temp: &temp });

    // Nếu bất kỳ bước nào lỗi: dọn temp mồ côi và khôi phục đích từ backup (nếu đã
    // backup nhưng chưa rename xong), đảm bảo đích luôn về trạng thái ban đầu và
    // không rò rỉ file tạm (07-Safety §2).
    let mut backup_made: Option<PathBuf> = None;
    let result = safe_copy_write(
        source,
        dest,
        &temp,
        &file_name,
        verify,
        cancel,
        backup_dir,
        on,
        &mut backup_made,
    );
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
        if let Some(backup) = &backup_made {
            if !dest.exists() && backup.exists() {
                let _ = std::fs::rename(backup, dest);
            }
        }
    }
    result
}

/// Phần ghi thực sự của `safe_copy` (tách riêng để `safe_copy` bắt lỗi và dọn dẹp).
#[allow(clippy::too_many_arguments)]
fn safe_copy_write(
    source: &Path,
    dest: &Path,
    temp: &Path,
    file_name: &str,
    verify: VerifyPolicy,
    cancel: &AtomicBool,
    backup_dir: Option<&Path>,
    on: SafeSink,
    backup_made: &mut Option<PathBuf>,
) -> Result<ExecResult, AppError> {
    let bytes = stream_copy(source, temp, cancel)?;
    verify_copy(source, temp, verify, cancel)?;
    let dest_hash = if verify == VerifyPolicy::Hash {
        Some(hash_file(temp, cancel)?)
    } else {
        None
    };

    // Backup đích cũ chỉ sau khi temp đã sẵn sàng (07-Safety §2).
    let mut backup_path = None;
    if let Some(bd) = backup_dir {
        if dest.exists() {
            std::fs::create_dir_all(bd)?;
            let backup = bd.join(format!("{file_name}.{}", uuid::Uuid::new_v4()));
            std::fs::rename(dest, &backup)?;
            *backup_made = Some(backup.clone());
            on(SafePoint::BackupCreated {
                dest,
                backup: &backup,
            });
            backup_path = Some(backup.to_string_lossy().into_owned());
        }
    }

    std::fs::rename(temp, dest)?;
    Ok(ExecResult {
        bytes,
        backup_path,
        dest_hash,
        destination_path: Some(dest.to_string_lossy().into_owned()),
    })
}

/// Xóa an toàn: chuyển file vào thư mục backup nội bộ thay vì xóa trực tiếp (07 §3, §10).
fn safe_delete(
    dest: &Path,
    backup_dir: Option<&Path>,
    on: SafeSink,
) -> Result<ExecResult, AppError> {
    if !dest.exists() {
        return Ok(ExecResult::noop());
    }
    // An toàn dữ liệu (07-Safety §2): không bao giờ xóa cứng. Mọi thao tác xóa
    // phải chuyển file sang backup nội bộ để còn rollback được. Thiếu backup_dir
    // là lỗi lập trình — thà báo lỗi còn hơn hủy dữ liệu không thể khôi phục.
    let bd = backup_dir
        .ok_or_else(|| AppError::Internal("từ chối xóa cứng: thiếu thư mục backup".into()))?;
    std::fs::create_dir_all(bd)?;
    let name = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".into());
    let backup = bd.join(format!("{name}.{}", uuid::Uuid::new_v4()));
    std::fs::rename(dest, &backup)?;
    on(SafePoint::BackupCreated {
        dest,
        backup: &backup,
    });
    let backup_path = Some(backup.to_string_lossy().into_owned());
    Ok(ExecResult {
        bytes: 0,
        backup_path,
        dest_hash: None,
        destination_path: Some(dest.to_string_lossy().into_owned()),
    })
}

/// Đối chiếu & dọn dẹp các action dở dang của một phiên bị gián đoạn
/// (07-Safety §6). Chỉ xử lý action chưa hoàn tất (không đụng
/// committed/failed/cancelled). Thao tác bảo thủ: dọn temp của ta, khôi phục
/// đích từ backup nếu đích mất; trường hợp không chắc để lại cho người dùng.
fn reconcile_actions(actions: &[SyncActionRow]) -> RecoveryReport {
    let mut rep = RecoveryReport::default();
    for a in actions {
        let st = ActionStatus::from_db(&a.status);
        if !matches!(
            st,
            ActionStatus::Prepared
                | ActionStatus::Running
                | ActionStatus::Copied
                | ActionStatus::Verified
        ) {
            continue;
        }
        let temp = a.temp_path.as_deref().map(Path::new);
        let dest = a.destination_path.as_deref().map(Path::new);
        let backup = a.backup_path.as_deref().map(Path::new);

        // 1) Dọn temp mồ côi (file tạm của ta, an toàn để xóa).
        if let Some(t) = temp {
            if t.exists() && std::fs::remove_file(t).is_ok() {
                rep.temp_cleaned += 1;
            }
        }
        // 2) Khôi phục / gắn cờ theo trạng thái đích + backup.
        match (dest, backup) {
            (Some(d), Some(b)) if !d.exists() && b.exists() => {
                if let Some(parent) = d.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if std::fs::rename(b, d).is_ok() {
                    rep.restored += 1;
                }
            }
            (Some(d), Some(b)) if d.exists() && b.exists() => {
                // Cả đích lẫn backup còn tồn tại: không rõ đã commit chưa.
                rep.needs_attention += 1;
            }
            _ => {}
        }
    }
    rep
}

/// Quét các phiên còn `running` khi khởi động (dấu hiệu crash), tự động dọn dẹp
/// an toàn rồi đánh dấu `interrupted` (07-Safety §6). Trả báo cáo tổng hợp.
/// Lỗi mở DB được nuốt để không chặn khởi động app.
pub fn recover_on_startup() -> RecoveryReport {
    let mut total = RecoveryReport::default();
    let conn = match open_database(&default_db_path()) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("Khôi phục: không mở được DB: {e}");
            return total;
        }
    };
    let sessions = match list_running_sessions(&conn) {
        Ok(s) => s,
        Err(e) => {
            tracing::warn!("Khôi phục: không đọc được phiên đang chạy: {e}");
            return total;
        }
    };
    for s in &sessions {
        let sid = EntityId::from_string(&s.id);
        if let Ok(actions) = list_actions(&conn, &s.id) {
            let rep = reconcile_actions(&actions);
            total.temp_cleaned += rep.temp_cleaned;
            total.restored += rep.restored;
            total.needs_attention += rep.needs_attention;
        }
        let _ = mark_session_interrupted(&conn, &sid);
        total.sessions_interrupted += 1;
    }
    if total.sessions_interrupted > 0 {
        tracing::warn!(
            "Khôi phục sau gián đoạn: {} phiên, dọn {} temp, khôi phục {} đích, {} cần chú ý",
            total.sessions_interrupted,
            total.temp_cleaned,
            total.restored,
            total.needs_attention
        );
    }
    total
}

/// Giữ backup 14 ngày để vẫn rollback được các phiên gần đây (07-Safety §4).
const BACKUP_MAX_AGE_MS: i64 = 14 * 24 * 60 * 60 * 1000;
/// Trần dung lượng tổng cho thư mục backup (van an toàn, xóa cũ nhất trước).
const BACKUP_MAX_TOTAL_BYTES: u64 = 10 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BackupFile {
    pub path: PathBuf,
    pub size: u64,
    pub modified_ms: i64,
}

/// Chọn các file backup cần xóa theo retention (thuần, dễ kiểm thử — 07-Safety §4):
/// (1) quá hạn tuổi; (2) nếu phần còn lại vượt trần dung lượng thì xóa cũ nhất
/// trước cho tới khi dưới trần. Giữ lại backup mới để không phá vỡ khả năng
/// rollback của các phiên gần đây.
pub(crate) fn select_backups_to_prune(
    files: &[BackupFile],
    now_ms: i64,
    max_age_ms: i64,
    max_total: u64,
) -> Vec<PathBuf> {
    let mut prune = Vec::new();
    let mut keep: Vec<&BackupFile> = Vec::new();
    for f in files {
        if now_ms - f.modified_ms > max_age_ms {
            prune.push(f.path.clone());
        } else {
            keep.push(f);
        }
    }
    let mut total: u64 = keep.iter().map(|f| f.size).sum();
    if total > max_total {
        keep.sort_by_key(|f| f.modified_ms); // cũ nhất trước
        for f in &keep {
            if total <= max_total {
                break;
            }
            prune.push(f.path.clone());
            total = total.saturating_sub(f.size);
        }
    }
    prune
}

/// Đọc thư mục backup và xóa các file theo chính sách retention (best-effort).
fn prune_backup_dir(dir: &Path, now_ms: i64) {
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut files = Vec::new();
    for e in rd.flatten() {
        let path = e.path();
        if !path.is_file() {
            continue;
        }
        if let Ok(meta) = e.metadata() {
            let modified_ms = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            files.push(BackupFile {
                path,
                size: meta.len(),
                modified_ms,
            });
        }
    }
    for p in select_backups_to_prune(&files, now_ms, BACKUP_MAX_AGE_MS, BACKUP_MAX_TOTAL_BYTES) {
        // Cơ hội cuối để phục hồi: đẩy bản sao lưu hết hạn vào Recycle Bin.
        // Nếu không được (không phải Windows, volume không hỗ trợ…) thì xóa cứng.
        if crate::platform::recycle::move_to_recycle_bin(&p).is_err() {
            let _ = std::fs::remove_file(&p);
        }
    }
}

/// Thực thi một mục plan thành một action thực tế.
pub(crate) fn execute_action(
    item: &PlanItem,
    folder_a: &str,
    folder_b: &str,
    verify: VerifyPolicy,
    cancel: &AtomicBool,
    on: SafeSink,
) -> Result<ExecResult, AppError> {
    match item.action {
        ActionKind::Skip => return Ok(ExecResult::noop()),
        ActionKind::Conflict
        | ActionKind::RenameInA
        | ActionKind::RenameInB
        | ActionKind::Error => {
            return Err(AppError::Internal(format!(
                "action '{}' chưa hỗ trợ — hãy giải quyết conflict trên plan trước",
                item.action.as_db()
            )));
        }
        ActionKind::KeepBoth => {
            return execute_keep_both(item, folder_a, folder_b, verify, cancel, on);
        }
        _ => {}
    }

    let src_root = item.source_side.map(|s| root_for(s, folder_a, folder_b));
    let dst_root = item
        .destination_side
        .map(|s| root_for(s, folder_a, folder_b));
    let src = src_root.map(|r: &Path| r.join(&item.relative_path));
    let dst = dst_root.map(|r: &Path| r.join(&item.relative_path));

    match item.action {
        ActionKind::CreateDirectory => {
            let d = dst.ok_or_else(|| AppError::Internal("thiếu destination".into()))?;
            // Chỉ đánh dấu để rollback xóa nếu thư mục do lần chạy này tạo mới
            // (tránh xóa thư mục vốn đã tồn tại của người dùng).
            let created = !d.exists();
            std::fs::create_dir_all(&d)?;
            Ok(ExecResult {
                bytes: 0,
                backup_path: None,
                dest_hash: None,
                destination_path: if created {
                    Some(d.to_string_lossy().into_owned())
                } else {
                    None
                },
            })
        }
        ActionKind::CopyAToB | ActionKind::CopyBToA => {
            let s = src.ok_or_else(|| AppError::Internal("thiếu source".into()))?;
            let d = dst.ok_or_else(|| AppError::Internal("thiếu dest".into()))?;
            stale_check(&s, item.source_size)?;
            // Copy giả định đích chưa tồn tại; nhưng nếu có file xuất hiện ở đích
            // giữa lúc quét và lúc chạy (TOCTOU), vẫn backup trước khi ghi đè để
            // không mất dữ liệu (07-Safety §2). safe_copy chỉ backup khi đích tồn tại.
            let backup = dst_root.map(internal_backup_dir);
            safe_copy(&s, &d, verify, cancel, backup.as_deref(), on)
        }
        ActionKind::ReplaceAToB | ActionKind::ReplaceBToA => {
            let s = src.ok_or_else(|| AppError::Internal("thiếu source".into()))?;
            let d = dst.ok_or_else(|| AppError::Internal("thiếu dest".into()))?;
            stale_check(&s, item.source_size)?;
            let backup = dst_root.map(internal_backup_dir);
            safe_copy(&s, &d, verify, cancel, backup.as_deref(), on)
        }
        ActionKind::DeleteFromA | ActionKind::DeleteFromB => {
            let d = dst.ok_or_else(|| AppError::Internal("thiếu dest để xóa".into()))?;
            let backup = dst_root.map(internal_backup_dir);
            safe_delete(&d, backup.as_deref(), on)
        }
        _ => unreachable!("execute_action với action đã lọc"),
    }
}

/// Tên file giữ bản còn lại khi KeepBoth (06-Sync §9, 02-User-Flows §5.4).
/// Ví dụ: `report.docx` → `report.conflict-from-B.1710000000.docx`.
pub fn conflict_alt_relative_path(relative_path: &str, from_side: &str, stamp: &str) -> String {
    let p = Path::new(relative_path);
    let stem = p
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("file");
    let file = match p.extension().and_then(|e| e.to_str()) {
        Some(ext) => format!("{stem}.conflict-from-{from_side}.{stamp}.{ext}"),
        None => format!("{stem}.conflict-from-{from_side}.{stamp}"),
    };
    match p.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => {
            parent.join(file).to_string_lossy().replace('\\', "/")
        }
        _ => file,
    }
}

fn stamp_secs() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_else(|_| "0".into())
}

/// Giữ cả hai bản: bản A giữ tên gốc (đồng bộ sang B), bản B lưu dưới tên conflict
/// deterministic trên cả hai phía (06-Sync §9).
fn execute_keep_both(
    item: &PlanItem,
    folder_a: &str,
    folder_b: &str,
    verify: VerifyPolicy,
    cancel: &AtomicBool,
    on: SafeSink,
) -> Result<ExecResult, AppError> {
    let path_a = Path::new(folder_a).join(&item.relative_path);
    let path_b = Path::new(folder_b).join(&item.relative_path);
    if !path_a.is_file() {
        return Err(AppError::SourceMissing(path_a.display().to_string()));
    }
    if !path_b.is_file() {
        return Err(AppError::DestinationMissing(path_b.display().to_string()));
    }

    let stamp = stamp_secs();
    let mut alt_rel = conflict_alt_relative_path(&item.relative_path, "B", &stamp);
    // Tránh collision nếu đã tồn tại tên conflict.
    let mut n = 0u32;
    while Path::new(folder_a).join(&alt_rel).exists() || Path::new(folder_b).join(&alt_rel).exists()
    {
        n += 1;
        alt_rel = conflict_alt_relative_path(&item.relative_path, "B", &format!("{stamp}-{n}"));
        if n > 50 {
            return Err(AppError::Internal(
                "không tạo được tên file conflict không trùng".into(),
            ));
        }
    }

    let alt_a = Path::new(folder_a).join(&alt_rel);
    let alt_b = Path::new(folder_b).join(&alt_rel);
    let backup_a = internal_backup_dir(Path::new(folder_a));
    let backup_b = internal_backup_dir(Path::new(folder_b));

    // 1) Lưu nội dung B sang tên conflict trên A.
    let r1 = safe_copy(&path_b, &alt_a, verify, cancel, Some(&backup_a), on)?;
    // 2) Lưu nội dung B sang tên conflict trên B.
    let r2 = safe_copy(&path_b, &alt_b, verify, cancel, Some(&backup_b), on)?;
    // 3) Đồng bộ bản A (tên gốc) sang B.
    let r3 = safe_copy(&path_a, &path_b, verify, cancel, Some(&backup_b), on)?;

    Ok(ExecResult {
        bytes: r1.bytes + r2.bytes + r3.bytes,
        backup_path: r3.backup_path.or(r2.backup_path).or(r1.backup_path),
        dest_hash: r3.dest_hash,
        // Rollback ưu tiên file conflict mới tạo trên A (an toàn hơn ghi đè path_b).
        destination_path: Some(alt_a.to_string_lossy().into_owned()),
    })
}

/// Thử lại lỗi tạm thời (06-Sync §7).
fn with_retry<F>(mut f: F) -> Result<ExecResult, AppError>
where
    F: FnMut() -> Result<ExecResult, AppError>,
{
    let mut attempt: i64 = 0;
    loop {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) => {
                if e.retryable() && attempt < 3 {
                    attempt += 1;
                    let backoff = [250u64, 1000, 3000][attempt as usize - 1];
                    std::thread::sleep(Duration::from_millis(backoff));
                    continue;
                }
                return Err(e);
            }
        }
    }
}

struct RunSummary {
    status: String,
    processed: u64,
    success: u64,
    failed: u64,
    skipped: u64,
    bytes: u64,
}

/// Chạy toàn bộ plan đã chọn, phát sự kiện tiến trình/kết thúc.
#[allow(clippy::too_many_arguments)]
pub fn run_sync(
    app: &tauri::AppHandle,
    session_id: &str,
    plan_id: &str,
    folder_a: &str,
    folder_b: &str,
    verify: VerifyPolicy,
    cancel: Arc<AtomicBool>,
    started: Instant,
    only_item_ids: Option<std::collections::HashSet<String>>,
) {
    let summary = (|| -> Result<RunSummary, AppError> {
        let conn = open_database(&default_db_path())?;
        let sid = EntityId::from_string(session_id);
        let mut items = load_selected_plan_items(&conn, plan_id)?;
        // Thử lại chỉ chạy tập con (các action đã thất bại) — GĐ6.
        if let Some(ids) = &only_item_ids {
            items.retain(|i| ids.contains(&i.id));
        }

        let mut processed = 0u64;
        let mut success = 0u64;
        let mut failed = 0u64;
        let mut skipped = 0u64;
        let mut bytes = 0u64;

        for item in &items {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let action_id = EntityId::new();
            insert_action(&conn, &action_id, &sid, &item.id, item.sequence_no)?;
            write_journal(&conn, &sid, &action_id, "prepared", None, None, None, false)?;

            // Persist các safe point vào DB + journal để khôi phục sau crash.
            let mut sink = |p: SafePoint| match p {
                SafePoint::TempCreated { dest, temp } => {
                    let d = dest.to_string_lossy();
                    let t = temp.to_string_lossy();
                    let _ = record_action_phase(
                        &conn,
                        &action_id,
                        ActionStatus::Copied,
                        Some(&d),
                        Some(&t),
                        None,
                    );
                    let _ = write_journal(
                        &conn,
                        &sid,
                        &action_id,
                        "temp_copy_started",
                        Some(&d),
                        Some(&t),
                        None,
                        false,
                    );
                }
                SafePoint::BackupCreated { dest, backup } => {
                    let d = dest.to_string_lossy();
                    let b = backup.to_string_lossy();
                    let _ = record_action_phase(
                        &conn,
                        &action_id,
                        ActionStatus::Verified,
                        Some(&d),
                        None,
                        Some(&b),
                    );
                    let _ = write_journal(
                        &conn,
                        &sid,
                        &action_id,
                        "backup_created",
                        Some(&d),
                        None,
                        Some(&b),
                        false,
                    );
                }
            };

            let exec =
                with_retry(|| execute_action(item, folder_a, folder_b, verify, &cancel, &mut sink));

            match exec {
                Ok(r) => {
                    update_action(
                        &conn,
                        &action_id,
                        ActionStatus::Committed,
                        r.bytes as i64,
                        None,
                        r.dest_hash.clone(),
                        r.backup_path.clone(),
                        None,
                        r.destination_path.clone(),
                        None,
                        None,
                        0,
                    )?;
                    write_journal(
                        &conn,
                        &sid,
                        &action_id,
                        "committed",
                        None,
                        None,
                        r.backup_path.as_deref(),
                        true,
                    )?;
                    if item.action == ActionKind::Skip {
                        skipped += 1;
                    } else {
                        success += 1;
                    }
                    bytes += r.bytes;
                }
                Err(AppError::Cancelled) => {
                    // Người dùng hủy giữa chừng: không tính là thất bại. safe_copy đã
                    // dọn temp và khôi phục đích, chỉ cần đánh dấu action đã hủy.
                    let _ = record_action_phase(
                        &conn,
                        &action_id,
                        ActionStatus::Cancelled,
                        None,
                        None,
                        None,
                    );
                }
                Err(e) => {
                    let code = e.code().to_string();
                    let msg = e.user_message_vi();
                    update_action(
                        &conn,
                        &action_id,
                        ActionStatus::Failed,
                        0,
                        None,
                        None,
                        None,
                        None,
                        None,
                        Some(code),
                        Some(msg),
                        0,
                    )?;
                    failed += 1;
                }
            }

            processed += 1;
            let _ = app.emit(
                "sync-progress",
                SyncProgressEvent {
                    session_id: session_id.to_string(),
                    processed,
                    success,
                    failed,
                    skipped,
                    bytes_copied: bytes,
                    current_path: item.relative_path.clone(),
                    elapsed_ms: started.elapsed().as_millis() as u64,
                },
            );
        }

        let cancelled = cancel.load(Ordering::Relaxed);
        let status = if cancelled { "cancelled" } else { "completed" };
        finalize_session(
            &conn,
            &sid,
            status,
            processed as i64,
            success as i64,
            failed as i64,
            skipped as i64,
            bytes as i64,
            None,
        )?;
        if status == "completed" {
            if let Ok(row) = get_session(&conn, &sid) {
                let profile_id = EntityId::from_string(&row.profile_id);
                let _ = mark_profile_success(&conn, &profile_id);
                // Chỉ lưu snapshot baseline khi đồng bộ hai chiều toàn phần
                // (không phải retry tập con) — dùng cho lần sau (06-Sync §8).
                if only_item_ids.is_none() {
                    if let Err(e) = save_two_way_snapshot(&conn, &row.plan_id, folder_a, folder_b) {
                        tracing::warn!("Không lưu được snapshot two-way: {e}");
                    }
                }
            }
        }
        // Dọn backup cũ theo retention (07-Safety §4), best-effort.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        prune_backup_dir(&internal_backup_dir(Path::new(folder_a)), now);
        prune_backup_dir(&internal_backup_dir(Path::new(folder_b)), now);
        Ok(RunSummary {
            status: status.to_string(),
            processed,
            success,
            failed,
            skipped,
            bytes,
        })
    })();

    match summary {
        Ok(s) => {
            let _ = app.emit(
                "sync-finished",
                SyncFinishedEvent {
                    session_id: session_id.to_string(),
                    status: s.status,
                    processed: s.processed,
                    success: s.success,
                    failed: s.failed,
                    skipped: s.skipped,
                    bytes_copied: s.bytes,
                    duration_ms: started.elapsed().as_millis() as u64,
                    error_message: None,
                },
            );
        }
        Err(e) => {
            let _ = app.emit(
                "sync-finished",
                SyncFinishedEvent {
                    session_id: session_id.to_string(),
                    status: "failed".to_string(),
                    processed: 0,
                    success: 0,
                    failed: 0,
                    skipped: 0,
                    bytes_copied: 0,
                    duration_ms: started.elapsed().as_millis() as u64,
                    error_message: Some(e.to_string()),
                },
            );
        }
    }
}

/// Tạo session và sinh session_id (dùng trong command trước khi spawn).
pub fn begin_session(profile_id: &str, plan_id: &str) -> Result<SyncStartResult, AppError> {
    let session_id = EntityId::new();
    let conn = open_database(&default_db_path())?;
    create_session(
        &conn,
        &session_id,
        &EntityId::from_string(plan_id),
        &EntityId::from_string(profile_id),
        env!("CARGO_PKG_VERSION"),
    )?;
    Ok(SyncStartResult {
        session_id: session_id.to_string(),
    })
}

/// Lấy báo cáo phiên (session + actions) để UI hiển thị.
pub fn session_report(
    session_id: &str,
) -> Result<
    (
        crate::engine::types::SyncSessionRow,
        Vec<crate::engine::types::SyncActionRow>,
    ),
    AppError,
> {
    let conn = open_database(&default_db_path())?;
    let row = get_session(&conn, &EntityId::from_string(session_id))?;
    let actions = list_actions(&conn, session_id)?;
    Ok((row, actions))
}

struct RollbackSummary {
    status: String,
    processed: u64,
    restored: u64,
    removed: u64,
    failed: u64,
}

/// Kết quả áp dụng rollback trên hệ thống file (không phụ thuộc DB/tauri).
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct RollbackCounts {
    pub processed: u64,
    pub restored: u64,
    pub removed: u64,
    pub failed: u64,
    pub cancelled: bool,
}

/// Hoàn tác một action đơn lẻ trên hệ thống file (thuần, dễ kiểm thử).
/// Trả về (restored, removed, failed) cộng thêm cho action này.
fn rollback_one(a: &SyncActionRow, counts: &mut RollbackCounts) {
    let done = a.status == "committed" || a.status == "copied" || a.status == "verified";
    if done {
        match (&a.backup_path, &a.destination_path) {
            // Có backup: khôi phục lại bản gốc đè lên đích (ghi đè/xóa trước đó).
            (Some(backup), Some(dest)) => {
                let bp = Path::new(backup);
                if bp.exists() {
                    if let Some(parent) = Path::new(dest).parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    match std::fs::rename(bp, Path::new(dest)) {
                        Ok(_) => counts.restored += 1,
                        Err(e) => {
                            tracing::error!("rollback khôi phục {dest} thất bại: {e}");
                            counts.failed += 1;
                        }
                    }
                }
            }
            // Không backup nhưng có đích: đích do lần chạy này tạo mới → xóa.
            (None, Some(dest)) => {
                let dp = Path::new(dest);
                if dp.exists() {
                    if dp.is_dir() {
                        // Chỉ xóa thư mục khi rỗng (tránh mất dữ liệu khác).
                        if std::fs::remove_dir(dp).is_ok() {
                            counts.removed += 1;
                        }
                    } else if std::fs::remove_file(dp).is_ok() {
                        counts.removed += 1;
                    } else {
                        tracing::error!("rollback xóa {dest} thất bại");
                        counts.failed += 1;
                    }
                }
            }
            // destination_path = None → action không đụng đến đích (Skip/noop):
            // KHÔNG làm gì để tránh xóa nhầm dữ liệu người dùng.
            _ => {}
        }
        // Dọn temp còn sót lại của action này.
        if let Some(tmp) = &a.temp_path {
            let _ = std::fs::remove_file(Path::new(tmp));
        }
    } else if let Some(tmp) = &a.temp_path {
        // Action dang dở: chỉ dọn temp.
        let _ = std::fs::remove_file(Path::new(tmp));
    }
    counts.processed += 1;
}

/// Áp dụng rollback cho toàn bộ danh sách action (đảo ngược thứ tự thực thi),
/// gọi `on_step` sau mỗi action để phát tiến trình. Thuần FS, dễ kiểm thử.
pub(crate) fn rollback_actions(
    actions: Vec<SyncActionRow>,
    cancel: &AtomicBool,
    mut on_step: impl FnMut(&RollbackCounts),
) -> RollbackCounts {
    let mut counts = RollbackCounts::default();
    for a in actions.into_iter().rev() {
        if cancel.load(Ordering::Relaxed) {
            counts.cancelled = true;
            break;
        }
        rollback_one(&a, &mut counts);
        on_step(&counts);
    }
    counts
}

/// Khôi phục một phiên đồng bộ về trạng thái trước khi chạy (07-Safety §5).
/// Thực hiện ngược thứ tự: khôi phục bản backup (nếu có) hoặc xóa file/thư mục
/// do sync tạo ra, dọn temp còn sót. Chỉ xóa thư mục khi đã rỗng để tránh mất
/// dữ liệu khác.
pub fn run_rollback(
    app: &tauri::AppHandle,
    session_id: &str,
    cancel: Arc<AtomicBool>,
    started: Instant,
) {
    let result = (|| -> Result<RollbackSummary, AppError> {
        let conn = open_database(&default_db_path())?;
        let actions = list_actions(&conn, session_id)?;

        let counts = rollback_actions(actions, &cancel, |c| {
            let _ = app.emit(
                "rollback-progress",
                RollbackProgressEvent {
                    session_id: session_id.to_string(),
                    processed: c.processed,
                    restored: c.restored,
                    removed: c.removed,
                    failed: c.failed,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                },
            );
        });

        let status = if counts.cancelled {
            "rollback_cancelled"
        } else {
            "rolled_back"
        };
        conn.execute(
            "UPDATE sync_sessions SET status=?2 WHERE id=?1",
            (session_id, status),
        )?;
        Ok(RollbackSummary {
            status: status.to_string(),
            processed: counts.processed,
            restored: counts.restored,
            removed: counts.removed,
            failed: counts.failed,
        })
    })();

    match result {
        Ok(s) => {
            let _ = app.emit(
                "rollback-finished",
                RollbackFinishedEvent {
                    session_id: session_id.to_string(),
                    status: s.status,
                    processed: s.processed,
                    restored: s.restored,
                    removed: s.removed,
                    failed: s.failed,
                    duration_ms: started.elapsed().as_millis() as u64,
                    error_message: None,
                },
            );
        }
        Err(e) => {
            let _ = app.emit(
                "rollback-finished",
                RollbackFinishedEvent {
                    session_id: session_id.to_string(),
                    status: "failed".to_string(),
                    processed: 0,
                    restored: 0,
                    removed: 0,
                    failed: 0,
                    duration_ms: started.elapsed().as_millis() as u64,
                    error_message: Some(e.to_string()),
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicBool;

    fn temp_root() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("foldersync_rb_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn conflict_alt_name_keeps_extension_and_parent() {
        let n = conflict_alt_relative_path("docs/report.docx", "B", "20260101-120000");
        assert_eq!(n, "docs/report.conflict-from-B.20260101-120000.docx");
        let n2 = conflict_alt_relative_path("readme", "B", "1");
        assert_eq!(n2, "readme.conflict-from-B.1");
    }

    #[test]
    fn keep_both_preserves_both_contents() {
        let root = temp_root();
        let a = root.join("A");
        let b = root.join("B");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("note.txt"), b"from-A").unwrap();
        fs::write(b.join("note.txt"), b"from-B").unwrap();

        let item = PlanItem {
            id: "i1".into(),
            plan_id: "p".into(),
            relative_path: "note.txt".into(),
            comparison_key: "note.txt".into(),
            action: ActionKind::KeepBoth,
            reason: "conflict_keep_both".into(),
            source_side: Some(ScanSide::A),
            destination_side: Some(ScanSide::B),
            source_size: Some(6),
            destination_size: Some(6),
            source_modified_ns: None,
            destination_modified_ns: None,
            source_hash: None,
            destination_hash: None,
            selected: true,
            risk_level: "high".into(),
            sequence_no: 1,
        };
        let cancel = AtomicBool::new(false);
        let mut sink = |_p: SafePoint| {};
        let r = execute_keep_both(
            &item,
            a.to_str().unwrap(),
            b.to_str().unwrap(),
            VerifyPolicy::Size,
            &cancel,
            &mut sink,
        )
        .unwrap();
        assert!(r.bytes > 0);
        assert_eq!(fs::read_to_string(a.join("note.txt")).unwrap(), "from-A");
        assert_eq!(fs::read_to_string(b.join("note.txt")).unwrap(), "from-A");
        // Bản B được lưu dưới tên conflict trên cả hai phía.
        let alt_a = fs::read_dir(&a)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .find(|n| n.contains("conflict-from-B"))
            .expect("alt on A");
        let alt_b = fs::read_dir(&b)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .find(|n| n.contains("conflict-from-B"))
            .expect("alt on B");
        assert_eq!(fs::read_to_string(a.join(&alt_a)).unwrap(), "from-B");
        assert_eq!(fs::read_to_string(b.join(&alt_b)).unwrap(), "from-B");
        fs::remove_dir_all(&root).unwrap();
    }

    /// Tạo SyncActionRow tối thiểu cho test rollback.
    fn action(
        seq: i64,
        status: &str,
        backup_path: Option<String>,
        destination_path: Option<String>,
    ) -> SyncActionRow {
        SyncActionRow {
            id: format!("a{seq}"),
            session_id: "s".into(),
            plan_item_id: format!("p{seq}"),
            sequence_no: seq,
            status: status.into(),
            started_at: None,
            finished_at: None,
            source_path: None,
            destination_path,
            temp_path: None,
            backup_path,
            bytes_copied: 0,
            source_hash: None,
            destination_hash: None,
            error_code: None,
            error_message: None,
            retry_count: 0,
        }
    }

    fn run(actions: Vec<SyncActionRow>) -> RollbackCounts {
        let cancel = AtomicBool::new(false);
        rollback_actions(actions, &cancel, |_| {})
    }

    #[test]
    fn rollback_removes_created_file() {
        let root = temp_root();
        let dest = root.join("new.txt");
        fs::write(&dest, b"created by sync").unwrap();

        let c = run(vec![action(
            0,
            "committed",
            None,
            Some(dest.to_string_lossy().into_owned()),
        )]);

        assert_eq!(c.removed, 1);
        assert_eq!(c.restored, 0);
        assert_eq!(c.failed, 0);
        assert!(!dest.exists(), "file do sync tạo phải bị xóa khi rollback");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rollback_restores_replaced_file() {
        let root = temp_root();
        let dest = root.join("doc.txt");
        let backup = root.join("doc.txt.bak");
        fs::write(&dest, b"NEW synced content").unwrap();
        fs::write(&backup, b"ORIGINAL content").unwrap();

        let c = run(vec![action(
            0,
            "committed",
            Some(backup.to_string_lossy().into_owned()),
            Some(dest.to_string_lossy().into_owned()),
        )]);

        assert_eq!(c.restored, 1);
        assert!(!backup.exists(), "backup phải được đổi tên về đích");
        assert_eq!(fs::read(&dest).unwrap(), b"ORIGINAL content");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rollback_restores_deleted_file() {
        let root = temp_root();
        let dest = root.join("gone.txt");
        let backup = root.join("gone.txt.bak");
        // dest đã bị xóa (chuyển vào backup) trong sync.
        fs::write(&backup, b"deleted file body").unwrap();

        let c = run(vec![action(
            0,
            "committed",
            Some(backup.to_string_lossy().into_owned()),
            Some(dest.to_string_lossy().into_owned()),
        )]);

        assert_eq!(c.restored, 1);
        assert!(dest.exists(), "file bị xóa phải được khôi phục");
        assert_eq!(fs::read(&dest).unwrap(), b"deleted file body");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rollback_never_touches_untouched_destination() {
        // An toàn dữ liệu: action Skip có destination_path=None → không được xóa gì.
        let root = temp_root();
        let user_file = root.join("keep.txt");
        fs::write(&user_file, b"user data must survive").unwrap();

        let c = run(vec![action(0, "committed", None, None)]);

        assert_eq!(c.removed, 0);
        assert_eq!(c.restored, 0);
        assert_eq!(c.processed, 1);
        assert!(user_file.exists(), "file người dùng không được đụng tới");
        assert_eq!(fs::read(&user_file).unwrap(), b"user data must survive");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rollback_removes_empty_dir_but_keeps_nonempty() {
        let root = temp_root();
        let empty_dir = root.join("empty");
        let full_dir = root.join("full");
        fs::create_dir(&empty_dir).unwrap();
        fs::create_dir(&full_dir).unwrap();
        fs::write(full_dir.join("x.txt"), b"x").unwrap();

        let c = run(vec![
            action(
                0,
                "committed",
                None,
                Some(empty_dir.to_string_lossy().into_owned()),
            ),
            action(
                1,
                "committed",
                None,
                Some(full_dir.to_string_lossy().into_owned()),
            ),
        ]);

        assert_eq!(c.removed, 1, "chỉ xóa thư mục rỗng");
        assert!(!empty_dir.exists());
        assert!(full_dir.exists(), "thư mục còn dữ liệu phải được giữ");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rollback_reverse_order_removes_file_then_dir() {
        // Sync tạo dir (seq 0) rồi file bên trong (seq 1). Rollback đảo ngược:
        // xóa file trước, dir thành rỗng và bị xóa sau.
        let root = temp_root();
        let dir = root.join("created");
        fs::create_dir(&dir).unwrap();
        let file = dir.join("inside.txt");
        fs::write(&file, b"data").unwrap();

        let c = run(vec![
            action(
                0,
                "committed",
                None,
                Some(dir.to_string_lossy().into_owned()),
            ),
            action(
                1,
                "committed",
                None,
                Some(file.to_string_lossy().into_owned()),
            ),
        ]);

        assert_eq!(c.removed, 2);
        assert!(!file.exists());
        assert!(
            !dir.exists(),
            "dir phải bị xóa sau khi file bên trong bị xóa"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rollback_cancel_stops_early() {
        let root = temp_root();
        let f1 = root.join("f1.txt");
        let f2 = root.join("f2.txt");
        fs::write(&f1, b"1").unwrap();
        fs::write(&f2, b"2").unwrap();

        let cancel = AtomicBool::new(true); // hủy ngay
        let c = rollback_actions(
            vec![
                action(
                    0,
                    "committed",
                    None,
                    Some(f1.to_string_lossy().into_owned()),
                ),
                action(
                    1,
                    "committed",
                    None,
                    Some(f2.to_string_lossy().into_owned()),
                ),
            ],
            &cancel,
            |_| {},
        );

        assert!(c.cancelled);
        assert_eq!(c.processed, 0);
        assert!(
            f1.exists() && f2.exists(),
            "hủy trước khi xử lý → không đụng file"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn rollback_ignores_failed_action() {
        // Action thất bại không nên bị coi là đã commit → không xóa đích.
        let root = temp_root();
        let dest = root.join("failed.txt");
        fs::write(&dest, b"still here").unwrap();

        let c = run(vec![action(
            0,
            "failed",
            None,
            Some(dest.to_string_lossy().into_owned()),
        )]);

        assert_eq!(c.removed, 0);
        assert!(dest.exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn safe_copy_records_destination_and_backup() {
        let root = temp_root();
        let src = root.join("src.txt");
        let dest = root.join("dst.txt");
        let backup_dir = root.join("bak");
        fs::write(&src, b"payload").unwrap();
        fs::write(&dest, b"old").unwrap();

        let cancel = AtomicBool::new(false);
        let mut noop = |_p: SafePoint| {};
        let r = safe_copy(
            &src,
            &dest,
            VerifyPolicy::Size,
            &cancel,
            Some(&backup_dir),
            &mut noop,
        )
        .unwrap();

        assert_eq!(
            r.destination_path.as_deref(),
            Some(dest.to_string_lossy().as_ref())
        );
        assert!(r.backup_path.is_some(), "replace phải tạo backup");
        assert_eq!(fs::read(&dest).unwrap(), b"payload");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn safe_delete_moves_to_backup_not_hard_delete() {
        let root = temp_root();
        let dest = root.join("gone.txt");
        let backup_dir = root.join("bak");
        fs::write(&dest, b"important").unwrap();

        let mut noop = |_p: SafePoint| {};
        let r = safe_delete(&dest, Some(&backup_dir), &mut noop).unwrap();

        assert!(!dest.exists(), "đích phải được dời đi");
        assert!(
            r.backup_path.is_some(),
            "xóa phải để lại backup rollback được"
        );
        let bak = std::path::PathBuf::from(r.backup_path.unwrap());
        assert_eq!(
            fs::read(&bak).unwrap(),
            b"important",
            "backup giữ nguyên dữ liệu"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn safe_delete_refuses_hard_delete_without_backup() {
        let root = temp_root();
        let dest = root.join("keep.txt");
        fs::write(&dest, b"data").unwrap();

        let mut noop = |_p: SafePoint| {};
        let r = safe_delete(&dest, None, &mut noop);

        assert!(r.is_err(), "thiếu backup_dir phải báo lỗi, không xóa cứng");
        assert!(dest.exists(), "file không được đụng tới khi từ chối xóa");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn safe_copy_reports_temp_and_backup_safe_points() {
        // Xác nhận thứ tự an toàn: temp trước, backup sau; safe point phát đúng.
        let root = temp_root();
        let src = root.join("s.txt");
        let dest = root.join("d.txt");
        let backup_dir = root.join("bak");
        fs::write(&src, b"payload").unwrap();
        fs::write(&dest, b"old").unwrap();

        let cancel = AtomicBool::new(false);
        let mut temp_seen = false;
        let mut backup_seen = false;
        let mut order: Vec<&'static str> = Vec::new();
        {
            let mut sink = |p: SafePoint| match p {
                SafePoint::TempCreated { .. } => {
                    temp_seen = true;
                    order.push("temp");
                }
                SafePoint::BackupCreated { .. } => {
                    backup_seen = true;
                    order.push("backup");
                }
            };
            safe_copy(
                &src,
                &dest,
                VerifyPolicy::Size,
                &cancel,
                Some(&backup_dir),
                &mut sink,
            )
            .unwrap();
        }
        assert!(temp_seen && backup_seen);
        assert_eq!(order, vec!["temp", "backup"], "temp phải trước backup");
        fs::remove_dir_all(&root).unwrap();
    }

    /// SyncActionRow cho test reconcile: có temp_path + destination + backup.
    fn recon_action(
        status: &str,
        destination_path: Option<String>,
        temp_path: Option<String>,
        backup_path: Option<String>,
    ) -> SyncActionRow {
        SyncActionRow {
            id: "a".into(),
            session_id: "s".into(),
            plan_item_id: "p".into(),
            sequence_no: 0,
            status: status.into(),
            started_at: None,
            finished_at: None,
            source_path: None,
            destination_path,
            temp_path,
            backup_path,
            bytes_copied: 0,
            source_hash: None,
            destination_hash: None,
            error_code: None,
            error_message: None,
            retry_count: 0,
        }
    }

    #[test]
    fn reconcile_cleans_orphan_temp() {
        let root = temp_root();
        let temp = root.join(".d.txt.foldersync.tmp");
        let dest = root.join("d.txt");
        fs::write(&temp, b"half written").unwrap();
        // đích chưa tồn tại (copy file mới, crash giữa chừng).
        let rep = reconcile_actions(&[recon_action(
            "copied",
            Some(dest.to_string_lossy().into_owned()),
            Some(temp.to_string_lossy().into_owned()),
            None,
        )]);
        assert_eq!(rep.temp_cleaned, 1);
        assert!(!temp.exists(), "temp mồ côi phải bị dọn");
        assert!(!dest.exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reconcile_restores_backup_when_dest_missing() {
        // Crash sau khi move đích cũ sang backup, trước khi rename temp → đích mất.
        let root = temp_root();
        let dest = root.join("d.txt");
        let backup = root.join("d.txt.bak");
        let temp = root.join(".d.txt.foldersync.tmp");
        fs::write(&backup, b"ORIGINAL").unwrap();
        fs::write(&temp, b"incomplete new").unwrap();
        let rep = reconcile_actions(&[recon_action(
            "verified",
            Some(dest.to_string_lossy().into_owned()),
            Some(temp.to_string_lossy().into_owned()),
            Some(backup.to_string_lossy().into_owned()),
        )]);
        assert_eq!(rep.temp_cleaned, 1);
        assert_eq!(rep.restored, 1);
        assert!(dest.exists(), "đích phải được khôi phục từ backup");
        assert_eq!(fs::read(&dest).unwrap(), b"ORIGINAL");
        assert!(!temp.exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reconcile_flags_when_dest_and_backup_both_exist() {
        // Không rõ đã commit chưa (cả đích lẫn backup còn) → để người dùng quyết.
        let root = temp_root();
        let dest = root.join("d.txt");
        let backup = root.join("d.txt.bak");
        fs::write(&dest, b"NEW").unwrap();
        fs::write(&backup, b"OLD").unwrap();
        let rep = reconcile_actions(&[recon_action(
            "verified",
            Some(dest.to_string_lossy().into_owned()),
            None,
            Some(backup.to_string_lossy().into_owned()),
        )]);
        assert_eq!(rep.needs_attention, 1);
        assert_eq!(rep.restored, 0);
        assert!(dest.exists() && backup.exists(), "không đụng gì khi mập mờ");
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reconcile_ignores_committed_and_failed() {
        let root = temp_root();
        let temp = root.join(".x.tmp");
        fs::write(&temp, b"leftover").unwrap();
        let dest = root.join("x.txt");
        // committed: đã xong, không đụng. failed: cũng bỏ qua.
        let rep = reconcile_actions(&[
            recon_action(
                "committed",
                Some(dest.to_string_lossy().into_owned()),
                Some(temp.to_string_lossy().into_owned()),
                None,
            ),
            recon_action(
                "failed",
                Some(dest.to_string_lossy().into_owned()),
                None,
                None,
            ),
        ]);
        assert_eq!(rep.temp_cleaned, 0);
        assert_eq!(rep.restored, 0);
        assert_eq!(rep.needs_attention, 0);
        assert!(temp.exists(), "temp của action đã committed không bị đụng");
        fs::remove_dir_all(&root).unwrap();
    }

    fn bf(name: &str, size: u64, modified_ms: i64) -> BackupFile {
        BackupFile {
            path: PathBuf::from(name),
            size,
            modified_ms,
        }
    }

    #[test]
    fn prune_removes_only_expired_backups() {
        let now = 100 * 24 * 60 * 60 * 1000; // ngày 100
        let files = vec![
            bf("old", 10, 0),          // quá 14 ngày → xóa
            bf("recent", 10, now - 1), // mới → giữ
        ];
        let prune = select_backups_to_prune(&files, now, BACKUP_MAX_AGE_MS, BACKUP_MAX_TOTAL_BYTES);
        assert_eq!(prune, vec![PathBuf::from("old")]);
    }

    #[test]
    fn prune_enforces_total_cap_oldest_first() {
        let now = 1_000_000i64;
        // Tất cả còn hạn tuổi, nhưng vượt trần dung lượng 25 byte.
        let files = vec![
            bf("a", 10, 1), // cũ nhất
            bf("b", 10, 2),
            bf("c", 10, 3), // mới nhất
        ];
        let prune = select_backups_to_prune(&files, now, i64::MAX, 25);
        // 30 > 25 → xóa cũ nhất (a) còn 20 <= 25 → dừng.
        assert_eq!(prune, vec![PathBuf::from("a")]);
    }

    #[test]
    fn prune_keeps_all_when_within_limits() {
        let now = 1_000_000i64;
        let files = vec![bf("a", 10, now - 1), bf("b", 10, now - 2)];
        let prune = select_backups_to_prune(&files, now, i64::MAX, 1000);
        assert!(prune.is_empty());
    }
}

use crate::app_state::{default_db_path, AppState};
use crate::database::connection::open_database;
use crate::database::profile_repository::get_profile;
use crate::database::scan_repository::{
    create_scan_session, finalize_scan_session, get_scan_session, insert_scan_entries,
    list_scan_entries,
};
use crate::domain::error::AppError;
use crate::domain::exclude::ExcludeMatcher;
use crate::domain::ids::EntityId;
use crate::scanner::engine::Scanner;
use crate::scanner::types::{
    ProgressInfo, ScanEntry, ScanFinishedEvent, ScanProgressEvent, ScanSession, ScanSide,
    ScanStartResult,
};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::Emitter;
use tauri::Manager;

/// Bắt đầu quét nền cho một profile. Trả về scan_id ngay; tiến trình/ kết thúc
/// được phát qua sự kiện `scan-progress` / `scan-finished`.
#[tauri::command]
pub async fn scan_start(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    profile_id: String,
) -> Result<ScanStartResult, AppError> {
    let pid = EntityId::from_string(profile_id);

    // Lấy cấu hình profile (không giữ lock lâu).
    let (folder_a, folder_b, follow_symlinks, exclude_rules) = {
        let conn = state.db.lock().unwrap();
        let profile = get_profile(&conn, &pid)?;
        (
            profile.folder_a.clone(),
            profile.folder_b.clone(),
            profile.follow_symlinks,
            profile.exclude_rules.clone(),
        )
    };

    let scan_id = EntityId::new();
    {
        let conn = state.db.lock().unwrap();
        create_scan_session(&conn, &scan_id, &pid)?;
    }

    let cancel = Arc::new(AtomicBool::new(false));
    state
        .scan_tokens
        .lock()
        .unwrap()
        .insert(scan_id.to_string(), cancel.clone());

    let exclude = ExcludeMatcher::from_rules(&exclude_rules);
    let scan_id_s = scan_id.to_string();
    let started = Instant::now();

    tauri::async_runtime::spawn_blocking(move || {
        run_scan(
            &app,
            &scan_id_s,
            &folder_a,
            &folder_b,
            follow_symlinks,
            exclude,
            cancel,
            started,
        );
        let s = app.state::<AppState>();
        s.scan_tokens.lock().unwrap().remove(&scan_id_s);
    });

    Ok(ScanStartResult {
        scan_id: scan_id.to_string(),
    })
}

/// Yêu cầu hủy một phiên quét đang chạy (an toàn, idempotent).
#[tauri::command]
pub fn scan_cancel(state: tauri::State<AppState>, scan_id: String) -> Result<(), AppError> {
    let tokens = state.scan_tokens.lock().unwrap();
    if let Some(tok) = tokens.get(&scan_id) {
        tok.store(true, Ordering::Relaxed);
    }
    // Nếu token đã bị xoá (quét xong) thì coi như đã hủy/hoàn tất: không lỗi.
    Ok(())
}

/// Truy vấn trạng thái hiện tại của một phiên quét.
#[tauri::command]
pub fn scan_status(
    state: tauri::State<AppState>,
    scan_id: String,
) -> Result<ScanSession, AppError> {
    let conn = state.db.lock().unwrap();
    get_scan_session(&conn, &EntityId::from_string(scan_id))
}

/// Lấy danh sách entry đã quét (phân trang) để xem trước.
#[tauri::command]
pub fn scan_entries(
    state: tauri::State<AppState>,
    scan_id: String,
    side: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<ScanEntry>, AppError> {
    let conn = state.db.lock().unwrap();
    let side = match side.as_deref() {
        Some("B") | Some("b") => Some(ScanSide::B),
        Some("A") | Some("a") => Some(ScanSide::A),
        _ => None,
    };
    list_scan_entries(
        &conn,
        &scan_id,
        side,
        limit.unwrap_or(500),
        offset.unwrap_or(0),
    )
}

/// Thực hiện quét cả hai bên, persist batch và phát sự kiện.
#[allow(clippy::too_many_arguments)]
fn run_scan(
    app: &tauri::AppHandle,
    scan_id: &str,
    folder_a: &str,
    folder_b: &str,
    follow_symlinks: bool,
    exclude: ExcludeMatcher,
    cancel: Arc<AtomicBool>,
    started: Instant,
) {
    let mut conn = match open_database(&default_db_path()) {
        Ok(c) => c,
        Err(e) => {
            tracing::error!("không mở được DB để quét: {e}");
            let _ = app.emit(
                "scan-finished",
                ScanFinishedEvent {
                    scan_id: scan_id.to_string(),
                    status: "failed".into(),
                    files_a: 0,
                    files_b: 0,
                    bytes_a: 0,
                    bytes_b: 0,
                    warning_count: 0,
                    error_count: 0,
                    duration_ms: started.elapsed().as_millis() as u64,
                    error_message: Some(e.to_string()),
                },
            );
            return;
        }
    };

    let scanner = Scanner::new(follow_symlinks, exclude, cancel);

    let side_a = match scanner.scan_side(
        Path::new(folder_a),
        ScanSide::A,
        |entries: &[ScanEntry], prog: ProgressInfo| {
            if let Err(e) = insert_scan_entries(&mut conn, scan_id, ScanSide::A, entries) {
                tracing::error!("persist entry A lỗi: {e}");
            }
            let _ = app.emit(
                "scan-progress",
                ScanProgressEvent {
                    scan_id: scan_id.to_string(),
                    side: ScanSide::A,
                    files_scanned: prog.files_scanned,
                    bytes_scanned: prog.bytes_scanned,
                    current_path: prog.current_path,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                },
            );
        },
    ) {
        Ok(r) => r,
        Err(AppError::Cancelled) => {
            finish(&mut conn, scan_id, "cancelled", 0, 0, 0, 0, 0, 0);
            emit_finished(app, scan_id, "cancelled", 0, 0, 0, 0, 0, 0, started, None);
            return;
        }
        Err(e) => {
            finish(&mut conn, scan_id, "failed", 0, 0, 0, 0, 0, 0);
            emit_finished(
                app,
                scan_id,
                "failed",
                0,
                0,
                0,
                0,
                0,
                0,
                started,
                Some(e.to_string()),
            );
            return;
        }
    };

    let side_b = match scanner.scan_side(
        Path::new(folder_b),
        ScanSide::B,
        |entries: &[ScanEntry], prog: ProgressInfo| {
            if let Err(e) = insert_scan_entries(&mut conn, scan_id, ScanSide::B, entries) {
                tracing::error!("persist entry B lỗi: {e}");
            }
            let _ = app.emit(
                "scan-progress",
                ScanProgressEvent {
                    scan_id: scan_id.to_string(),
                    side: ScanSide::B,
                    files_scanned: prog.files_scanned,
                    bytes_scanned: prog.bytes_scanned,
                    current_path: prog.current_path,
                    elapsed_ms: started.elapsed().as_millis() as u64,
                },
            );
        },
    ) {
        Ok(r) => r,
        Err(AppError::Cancelled) => {
            finish(
                &mut conn,
                scan_id,
                "cancelled",
                side_a.file_count as i64,
                side_a.byte_count as i64,
                0,
                0,
                side_a.warning_count as i64,
                side_a.error_count as i64,
            );
            emit_finished(
                app,
                scan_id,
                "cancelled",
                side_a.file_count as i64,
                side_a.byte_count as i64,
                0,
                0,
                side_a.warning_count as i64,
                side_a.error_count as i64,
                started,
                None,
            );
            return;
        }
        Err(e) => {
            finish(
                &mut conn,
                scan_id,
                "failed",
                side_a.file_count as i64,
                side_a.byte_count as i64,
                0,
                0,
                side_a.warning_count as i64,
                side_a.error_count as i64,
            );
            emit_finished(
                app,
                scan_id,
                "failed",
                side_a.file_count as i64,
                side_a.byte_count as i64,
                0,
                0,
                side_a.warning_count as i64,
                side_a.error_count as i64,
                started,
                Some(e.to_string()),
            );
            return;
        }
    };

    let (files_a, bytes_a, wa, ea) = (
        side_a.file_count as i64,
        side_a.byte_count as i64,
        side_a.warning_count as i64,
        side_a.error_count as i64,
    );
    let (files_b, bytes_b, wb, eb) = (
        side_b.file_count as i64,
        side_b.byte_count as i64,
        side_b.warning_count as i64,
        side_b.error_count as i64,
    );
    finish(
        &mut conn,
        scan_id,
        "completed",
        files_a,
        files_b,
        bytes_a,
        bytes_b,
        wa + wb,
        ea + eb,
    );
    emit_finished(
        app,
        scan_id,
        "completed",
        files_a,
        files_b,
        bytes_a,
        bytes_b,
        wa + wb,
        ea + eb,
        started,
        None,
    );
}

#[allow(clippy::too_many_arguments)]
fn finish(
    conn: &mut rusqlite::Connection,
    scan_id: &str,
    status: &str,
    files_a: i64,
    files_b: i64,
    bytes_a: i64,
    bytes_b: i64,
    warnings: i64,
    errors: i64,
) {
    let sid = EntityId::from_string(scan_id);
    if let Err(e) = finalize_scan_session(
        conn, &sid, status, files_a, files_b, bytes_a, bytes_b, warnings, errors,
    ) {
        tracing::error!("finalize scan {scan_id} lỗi: {e}");
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_finished(
    app: &tauri::AppHandle,
    scan_id: &str,
    status: &str,
    files_a: i64,
    files_b: i64,
    bytes_a: i64,
    bytes_b: i64,
    warnings: i64,
    errors: i64,
    started: Instant,
    error_message: Option<String>,
) {
    let _ = app.emit(
        "scan-finished",
        ScanFinishedEvent {
            scan_id: scan_id.to_string(),
            status: status.to_string(),
            files_a,
            files_b,
            bytes_a,
            bytes_b,
            warning_count: warnings,
            error_count: errors,
            duration_ms: started.elapsed().as_millis() as u64,
            error_message,
        },
    );
}

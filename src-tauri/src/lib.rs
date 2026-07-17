mod app_state;
mod commands;
mod database;
mod domain;
mod e2e_smoke;
mod engine;
mod planner;
mod platform;
mod scanner;
mod scheduler;
mod telemetry;

use app_state::{default_db_path, AppState};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{TrayIconBuilder, TrayIconEvent};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    telemetry::logging::init_logging();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let db_path = default_db_path();
            let state = AppState::new(db_path)
                .map_err(|e| -> Box<dyn std::error::Error> { e.to_string().into() })?;
            app.manage(state);
            // Khôi phục sau gián đoạn: dọn temp mồ côi, khôi phục đích từ backup,
            // đánh dấu phiên còn 'running' thành 'interrupted' (07-Safety §6).
            let _ = engine::sync_engine::recover_on_startup();
            setup_tray(app.handle())?;
            start_scheduler(app.handle().clone());
            tracing::info!("FolderSync Desktop khởi động thành công");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::profile_commands::profile_create,
            commands::profile_commands::profile_update,
            commands::profile_commands::profile_delete,
            commands::profile_commands::profile_list,
            commands::profile_commands::profile_validate_paths,
            commands::scan_commands::scan_start,
            commands::scan_commands::scan_cancel,
            commands::scan_commands::scan_status,
            commands::scan_commands::scan_entries,
            commands::plan_commands::plan_build,
            commands::plan_commands::plan_cancel,
            commands::plan_commands::plan_status,
            commands::plan_commands::plan_summary,
            commands::plan_commands::plan_risk,
            commands::plan_commands::plan_items,
            commands::plan_commands::plan_item_set_selected,
            commands::plan_commands::plan_item_resolve,
            commands::sync_commands::sync_start,
            commands::sync_commands::sync_retry_failed,
            commands::sync_commands::sync_export_report,
            commands::sync_commands::sync_cancel,
            commands::sync_commands::sync_status,
            commands::sync_commands::sync_report,
            commands::sync_commands::sync_sessions,
            commands::sync_commands::sync_rollback,
            commands::sync_commands::recovery_pending,
            commands::sync_commands::recovery_dismiss,
            commands::diagnostics_commands::logs_tail,
            commands::diagnostics_commands::logs_clear,
            commands::diagnostics_commands::logs_open_folder,
            commands::diagnostics_commands::diagnostic_export,
            commands::settings_commands::settings_get_all,
            commands::settings_commands::settings_get,
            commands::settings_commands::settings_set,
            commands::volume_commands::volume_query,
            commands::volume_commands::volume_list,
            commands::volume_commands::drive_binding_list,
            commands::volume_commands::drive_binding_upsert,
            commands::volume_commands::drive_binding_delete,
            commands::volume_commands::drive_binding_detect,
            commands::system_commands::autostart_get,
            commands::system_commands::autostart_set,
            commands::system_commands::window_hide,
            commands::system_commands::window_show,
            commands::schedule_commands::schedule_get,
            commands::schedule_commands::schedule_set,
            commands::schedule_commands::schedule_list_due,
            commands::schedule_commands::schedule_next_run,
            commands::schedule_commands::schedule_mark_run,
        ])
        .run(tauri::generate_context!())
        .expect("lỗi khi chạy FolderSync Desktop");
}

/// Vòng lặp scheduler nội bộ: mỗi 60s kiểm tra profile đến hạn và phát sự kiện
/// `schedule-due` để frontend kích hoạt luồng đồng bộ (tôn trọng chính sách an
/// toàn, không tự chạy silent sync có xóa — 09-Windows §12). Đánh dấu last_run
/// khi phát sự kiện để tránh phát lặp mỗi tick.
fn start_scheduler(app: tauri::AppHandle) {
    use tauri::Emitter;
    tauri::async_runtime::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            ticker.tick().await;
            let state = app.state::<AppState>();
            let now = database::migrations::now_ms();
            let due: Vec<String> = {
                let conn = state.db.lock().unwrap();
                let enabled = match scheduler::repository::list_enabled(&conn) {
                    Ok(list) => list,
                    Err(_) => continue,
                };
                let ids = scheduler::due_profile_ids(&enabled, now);
                for id in &ids {
                    let _ = scheduler::repository::mark_run(&conn, id, now);
                }
                ids
            };
            if !due.is_empty() {
                tracing::info!("scheduler: {} profile đến hạn đồng bộ", due.len());
                let _ = app.emit("schedule-due", &due);
            }
        }
    });
}

/// Tạo biểu tượng khay hệ thống với menu Hiện/Thoát và click hiện lại cửa sổ
/// (09-Windows §12). Icon dùng lại icon mặc định của ứng dụng.
fn setup_tray(app: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let show = MenuItemBuilder::with_id("show", "Hiện cửa sổ").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Thoát").build(app)?;
    let menu = MenuBuilder::new(app).items(&[&show, &quit]).build()?;

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("FolderSync Desktop")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { .. } = event {
                show_main_window(&tray.app_handle().clone());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

/// Hiện và focus cửa sổ chính (dùng cho tray).
fn show_main_window(app: &tauri::AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.set_focus();
    }
}

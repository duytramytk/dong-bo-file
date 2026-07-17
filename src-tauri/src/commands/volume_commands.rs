//! Lệnh liên quan nhận dạng volume và drive binding (GĐ9, 09-Windows §11).

use crate::database::drive_binding_repository::{self, DriveBinding};
use crate::domain::error::AppError;
use crate::domain::ids::EntityId;
use crate::platform::filesystem::{list_volumes, volume_info, VolumeInfo};
use crate::AppState;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Truy vấn thông tin volume của một đường dẫn.
#[tauri::command]
pub fn volume_query(path: String) -> Result<Option<VolumeInfo>, AppError> {
    Ok(volume_info(Path::new(&path)))
}

/// Danh sách volume đang gắn trên máy.
#[tauri::command]
pub fn volume_list() -> Result<Vec<VolumeInfo>, AppError> {
    Ok(list_volumes())
}

/// Payload tạo/cập nhật drive binding từ frontend (id sinh ở backend nếu rỗng).
#[derive(Debug, Clone, Deserialize)]
pub struct DriveBindingInput {
    #[serde(default)]
    pub id: Option<String>,
    pub profile_id: String,
    pub side: String,
    #[serde(default)]
    pub volume_serial: Option<String>,
    #[serde(default)]
    pub volume_label: Option<String>,
    #[serde(default)]
    pub filesystem: Option<String>,
    #[serde(default)]
    pub expected_root: Option<String>,
    #[serde(default)]
    pub last_drive_letter: Option<String>,
    #[serde(default = "default_true")]
    pub auto_prompt: bool,
}

fn default_true() -> bool {
    true
}

#[tauri::command]
pub fn drive_binding_list(
    state: tauri::State<AppState>,
    profile_id: String,
) -> Result<Vec<DriveBinding>, AppError> {
    let conn = state.db.lock().unwrap();
    drive_binding_repository::list_for_profile(&conn, &profile_id)
}

#[tauri::command]
pub fn drive_binding_upsert(
    state: tauri::State<AppState>,
    input: DriveBindingInput,
) -> Result<DriveBinding, AppError> {
    if input.side != "a" && input.side != "b" {
        return Err(AppError::InvalidPath("side phải là 'a' hoặc 'b'".into()));
    }
    let binding = DriveBinding {
        id: input.id.unwrap_or_else(|| EntityId::new().to_string()),
        profile_id: input.profile_id,
        side: input.side,
        volume_serial: input.volume_serial,
        volume_label: input.volume_label,
        filesystem: input.filesystem,
        expected_root: input.expected_root,
        last_drive_letter: input.last_drive_letter,
        auto_prompt: input.auto_prompt,
    };
    let conn = state.db.lock().unwrap();
    drive_binding_repository::upsert(&conn, &binding)?;
    Ok(binding)
}

#[tauri::command]
pub fn drive_binding_delete(state: tauri::State<AppState>, id: String) -> Result<(), AppError> {
    let conn = state.db.lock().unwrap();
    drive_binding_repository::delete(&conn, &id)
}

/// Kết quả khớp một binding với volume hiện đang gắn.
#[derive(Debug, Clone, Serialize)]
pub struct VolumeMatch {
    pub binding: DriveBinding,
    pub current_root: Option<String>,
    pub current_drive_letter: Option<String>,
}

/// Phát hiện các binding có volume tương ứng đang được gắn (theo serial).
/// Không tự chạy sync — chỉ trả kết quả để UI nhắc người dùng (09-Windows §11).
#[tauri::command]
pub fn drive_binding_detect(state: tauri::State<AppState>) -> Result<Vec<VolumeMatch>, AppError> {
    let volumes = list_volumes();
    let conn = state.db.lock().unwrap();
    let mut matches = Vec::new();
    for v in &volumes {
        let serial = match &v.serial {
            Some(s) => s,
            None => continue,
        };
        for binding in drive_binding_repository::list_by_serial(&conn, serial)? {
            matches.push(VolumeMatch {
                binding,
                current_root: v.root.clone(),
                current_drive_letter: v.drive_letter.clone(),
            });
        }
    }
    Ok(matches)
}

use crate::domain::error::AppError;
use crate::domain::exclude::ExcludeRule;
use crate::domain::ids::EntityId;
use crate::domain::policy::{ConflictPolicy, DeletePolicy, VerifyPolicy};
use crate::domain::sync_mode::SyncMode;
use crate::platform::filesystem::validate_paths;
use crate::AppState;
use serde::Deserialize;
use std::path::Path;

/// Payload tạo/sửa profile từ frontend.
#[derive(Debug, Clone, Deserialize)]
pub struct ProfileInputPayload {
    pub name: String,
    pub folder_a: String,
    pub folder_b: String,
    #[serde(default)]
    pub sync_mode: SyncMode,
    #[serde(default)]
    pub conflict_policy: ConflictPolicy,
    #[serde(default)]
    pub delete_policy: DeletePolicy,
    #[serde(default)]
    pub verify_policy: VerifyPolicy,
    #[serde(default)]
    pub follow_symlinks: bool,
    #[serde(default)]
    pub exclude_rules: Vec<ExcludeRule>,
}

#[tauri::command]
pub fn profile_create(
    state: tauri::State<AppState>,
    input: ProfileInputPayload,
) -> Result<crate::database::profile_repository::Profile, AppError> {
    let profile_input = to_profile_input(&input)?;
    let mut conn = state.db.lock().unwrap();
    crate::database::profile_repository::create_profile(&mut conn, &profile_input)
}

#[tauri::command]
pub fn profile_update(
    state: tauri::State<AppState>,
    id: String,
    input: ProfileInputPayload,
) -> Result<crate::database::profile_repository::Profile, AppError> {
    let profile_input = to_profile_input(&input)?;
    let mut conn = state.db.lock().unwrap();
    crate::database::profile_repository::update_profile(
        &mut conn,
        &EntityId::from_string(id),
        &profile_input,
    )
}

#[tauri::command]
pub fn profile_delete(state: tauri::State<AppState>, id: String) -> Result<(), AppError> {
    let conn = state.db.lock().unwrap();
    crate::database::profile_repository::delete_profile(&conn, &EntityId::from_string(id))
}

#[tauri::command]
pub fn profile_list(
    state: tauri::State<AppState>,
) -> Result<Vec<crate::database::profile_repository::Profile>, AppError> {
    let conn = state.db.lock().unwrap();
    crate::database::profile_repository::list_profiles(&conn)
}

#[tauri::command]
pub fn profile_validate_paths(
    folder_a: String,
    folder_b: String,
) -> Result<crate::platform::filesystem::PathValidation, AppError> {
    let a = Path::new(&folder_a);
    let b = Path::new(&folder_b);
    validate_paths(a, b)
}

fn to_profile_input(
    input: &ProfileInputPayload,
) -> Result<crate::database::profile_repository::ProfileInput, AppError> {
    if input.name.trim().is_empty() {
        return Err(AppError::InvalidPath("tên profile không được rỗng".into()));
    }
    if input.folder_a.trim().is_empty() || input.folder_b.trim().is_empty() {
        return Err(AppError::InvalidPath("hai thư mục không được rỗng".into()));
    }
    Ok(crate::database::profile_repository::ProfileInput {
        name: input.name.trim().to_string(),
        folder_a: input.folder_a.clone(),
        folder_b: input.folder_b.clone(),
        sync_mode: input.sync_mode,
        conflict_policy: input.conflict_policy,
        delete_policy: input.delete_policy,
        verify_policy: input.verify_policy,
        follow_symlinks: input.follow_symlinks,
        exclude_rules: input.exclude_rules.clone(),
    })
}

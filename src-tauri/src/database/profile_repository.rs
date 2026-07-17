use crate::database::migrations::now_ms;
use crate::domain::error::AppError;
use crate::domain::exclude::ExcludeRule;
use crate::domain::ids::EntityId;
use crate::domain::policy::{ConflictPolicy, DeletePolicy, VerifyPolicy};
use crate::domain::sync_mode::SyncMode;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: EntityId,
    pub name: String,
    pub folder_a: String,
    pub folder_b: String,
    pub sync_mode: SyncMode,
    pub conflict_policy: ConflictPolicy,
    pub delete_policy: DeletePolicy,
    pub verify_policy: VerifyPolicy,
    pub follow_symlinks: bool,
    pub enabled: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub last_success_at: Option<i64>,
    pub exclude_rules: Vec<ExcludeRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileInput {
    pub name: String,
    pub folder_a: String,
    pub folder_b: String,
    pub sync_mode: SyncMode,
    pub conflict_policy: ConflictPolicy,
    pub delete_policy: DeletePolicy,
    pub verify_policy: VerifyPolicy,
    pub follow_symlinks: bool,
    pub exclude_rules: Vec<ExcludeRule>,
}

pub fn create_profile(conn: &mut Connection, input: &ProfileInput) -> Result<Profile, AppError> {
    let id = EntityId::new();
    let now = now_ms();

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO sync_profiles
            (id, name, folder_a, folder_b, sync_mode, conflict_policy, delete_policy,
             verify_policy, follow_symlinks, enabled, created_at, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,1,?10,?11)",
        rusqlite::params![
            id.as_str(),
            input.name,
            input.folder_a,
            input.folder_b,
            serde_json::to_string(&input.sync_mode)?,
            serde_json::to_string(&input.conflict_policy)?,
            serde_json::to_string(&input.delete_policy)?,
            serde_json::to_string(&input.verify_policy)?,
            input.follow_symlinks as i64,
            now,
            now,
        ],
    )?;

    insert_exclude_rules(&tx, &id, &input.exclude_rules)?;
    tx.commit()?;

    get_profile(conn, &id)
}

pub fn update_profile(
    conn: &mut Connection,
    id: &EntityId,
    input: &ProfileInput,
) -> Result<Profile, AppError> {
    let now = now_ms();
    let tx = conn.transaction()?;
    let affected = tx.execute(
        "UPDATE sync_profiles SET
            name=?2, folder_a=?3, folder_b=?4, sync_mode=?5, conflict_policy=?6,
            delete_policy=?7, verify_policy=?8, follow_symlinks=?9, updated_at=?10
         WHERE id=?1",
        rusqlite::params![
            id.as_str(),
            input.name,
            input.folder_a,
            input.folder_b,
            serde_json::to_string(&input.sync_mode)?,
            serde_json::to_string(&input.conflict_policy)?,
            serde_json::to_string(&input.delete_policy)?,
            serde_json::to_string(&input.verify_policy)?,
            input.follow_symlinks as i64,
            now,
        ],
    )?;
    if affected == 0 {
        return Err(AppError::ProfileNotFound(id.to_string()));
    }
    tx.execute(
        "DELETE FROM exclude_rules WHERE profile_id=?1",
        [id.as_str()],
    )?;
    insert_exclude_rules(&tx, id, &input.exclude_rules)?;
    tx.commit()?;
    get_profile(conn, id)
}

pub fn delete_profile(conn: &Connection, id: &EntityId) -> Result<(), AppError> {
    let affected = conn.execute("DELETE FROM sync_profiles WHERE id=?1", [id.as_str()])?;
    if affected == 0 {
        return Err(AppError::ProfileNotFound(id.to_string()));
    }
    Ok(())
}

/// Cập nhật thời điểm chạy thành công gần nhất (dùng sau khi sync hoàn tất).
pub fn mark_profile_success(conn: &Connection, id: &EntityId) -> Result<(), AppError> {
    conn.execute(
        "UPDATE sync_profiles SET last_success_at=?2 WHERE id=?1",
        (id.as_str(), now_ms()),
    )?;
    Ok(())
}

pub fn list_profiles(conn: &Connection) -> Result<Vec<Profile>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, folder_a, folder_b, sync_mode, conflict_policy, delete_policy,
                verify_policy, follow_symlinks, enabled, created_at, updated_at, last_success_at
         FROM sync_profiles ORDER BY updated_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, String>(7)?,
            row.get::<_, i64>(8)?,
            row.get::<_, i64>(9)?,
            row.get::<_, i64>(10)?,
            row.get::<_, i64>(11)?,
            row.get::<_, Option<i64>>(12)?,
        ))
    })?;
    let mut profiles = Vec::new();
    for r in rows {
        let (id, name, fa, fb, sm, cp, dp, vp, fs, en, ca, ua, lsa) = r?;
        let pid = EntityId::from_string(id);
        profiles.push(Profile {
            id: pid.clone(),
            name,
            folder_a: fa,
            folder_b: fb,
            sync_mode: serde_json::from_str(&sm)?,
            conflict_policy: serde_json::from_str(&cp)?,
            delete_policy: serde_json::from_str(&dp)?,
            verify_policy: serde_json::from_str(&vp)?,
            follow_symlinks: fs != 0,
            enabled: en != 0,
            created_at: ca,
            updated_at: ua,
            last_success_at: lsa,
            exclude_rules: get_exclude_rules(conn, &pid)?,
        });
    }
    Ok(profiles)
}

pub fn get_profile(conn: &Connection, id: &EntityId) -> Result<Profile, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, name, folder_a, folder_b, sync_mode, conflict_policy, delete_policy,
                verify_policy, follow_symlinks, enabled, created_at, updated_at, last_success_at
         FROM sync_profiles WHERE id=?1",
    )?;
    let row = stmt.query_row([id.as_str()], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, String>(7)?,
            row.get::<_, i64>(8)?,
            row.get::<_, i64>(9)?,
            row.get::<_, i64>(10)?,
            row.get::<_, i64>(11)?,
            row.get::<_, Option<i64>>(12)?,
        ))
    })?;
    let (id_s, name, fa, fb, sm, cp, dp, vp, fs, en, ca, ua, lsa) = row;
    Ok(Profile {
        id: EntityId::from_string(id_s),
        name,
        folder_a: fa,
        folder_b: fb,
        sync_mode: serde_json::from_str(&sm)?,
        conflict_policy: serde_json::from_str(&cp)?,
        delete_policy: serde_json::from_str(&dp)?,
        verify_policy: serde_json::from_str(&vp)?,
        follow_symlinks: fs != 0,
        enabled: en != 0,
        created_at: ca,
        updated_at: ua,
        last_success_at: lsa,
        exclude_rules: get_exclude_rules(conn, id)?,
    })
}

fn insert_exclude_rules(
    conn: &rusqlite::Transaction,
    profile_id: &EntityId,
    rules: &[ExcludeRule],
) -> Result<(), AppError> {
    for (i, rule) in rules.iter().enumerate() {
        conn.execute(
            "INSERT INTO exclude_rules (id, profile_id, pattern, rule_order, enabled)
             VALUES (?1,?2,?3,?4,?5)",
            (
                EntityId::new().as_str(),
                profile_id.as_str(),
                &rule.pattern,
                i as i64,
                rule.enabled as i64,
            ),
        )?;
    }
    Ok(())
}

fn get_exclude_rules(
    conn: &Connection,
    profile_id: &EntityId,
) -> Result<Vec<ExcludeRule>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT pattern, enabled FROM exclude_rules WHERE profile_id=?1 ORDER BY rule_order",
    )?;
    let rows = stmt.query_map([profile_id.as_str()], |row| {
        Ok(ExcludeRule {
            pattern: row.get::<_, String>(0)?,
            enabled: row.get::<_, i64>(1)? != 0,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

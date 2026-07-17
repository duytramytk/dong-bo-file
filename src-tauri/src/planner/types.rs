pub use crate::scanner::types::ScanSide;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Loại action trong plan (06-Sync §2). MVP dùng CreateDirectory/Copy/Replace/Skip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    CreateDirectory,
    CopyAToB,
    CopyBToA,
    ReplaceAToB,
    ReplaceBToA,
    DeleteFromA,
    DeleteFromB,
    RenameInA,
    RenameInB,
    KeepBoth,
    Skip,
    Conflict,
    Error,
}

impl ActionKind {
    pub fn as_db(&self) -> &'static str {
        match self {
            ActionKind::CreateDirectory => "create_directory",
            ActionKind::CopyAToB => "copy_a_to_b",
            ActionKind::CopyBToA => "copy_b_to_a",
            ActionKind::ReplaceAToB => "replace_a_to_b",
            ActionKind::ReplaceBToA => "replace_b_to_a",
            ActionKind::DeleteFromA => "delete_from_a",
            ActionKind::DeleteFromB => "delete_from_b",
            ActionKind::RenameInA => "rename_in_a",
            ActionKind::RenameInB => "rename_in_b",
            ActionKind::KeepBoth => "keep_both",
            ActionKind::Skip => "skip",
            ActionKind::Conflict => "conflict",
            ActionKind::Error => "error",
        }
    }

    pub fn from_db(s: &str) -> ActionKind {
        match s {
            "create_directory" => ActionKind::CreateDirectory,
            "copy_a_to_b" => ActionKind::CopyAToB,
            "copy_b_to_a" => ActionKind::CopyBToA,
            "replace_a_to_b" => ActionKind::ReplaceAToB,
            "replace_b_to_a" => ActionKind::ReplaceBToA,
            "delete_from_a" => ActionKind::DeleteFromA,
            "delete_from_b" => ActionKind::DeleteFromB,
            "rename_in_a" => ActionKind::RenameInA,
            "rename_in_b" => ActionKind::RenameInB,
            "keep_both" => ActionKind::KeepBoth,
            "skip" => ActionKind::Skip,
            "conflict" => ActionKind::Conflict,
            "error" => ActionKind::Error,
            _ => ActionKind::Skip,
        }
    }

    /// Action engine hiện thực thi được (MVP + mirror/two-way + keep_both).
    /// Conflict / Rename chưa có executor — không auto-select.
    pub fn is_actionable(&self) -> bool {
        matches!(
            self,
            ActionKind::CreateDirectory
                | ActionKind::CopyAToB
                | ActionKind::CopyBToA
                | ActionKind::ReplaceAToB
                | ActionKind::ReplaceBToA
                | ActionKind::DeleteFromA
                | ActionKind::DeleteFromB
                | ActionKind::KeepBoth
        )
    }

    /// Action đã chọn nhưng engine chưa hỗ trợ — chặn trước khi tạo session.
    pub fn is_unsupported_execution(&self) -> bool {
        matches!(
            self,
            ActionKind::Conflict
                | ActionKind::RenameInA
                | ActionKind::RenameInB
                | ActionKind::Error
        )
    }
}

#[cfg(test)]
mod tests {
    use super::ActionKind;

    #[test]
    fn from_db_roundtrip_common_actions() {
        for kind in [
            ActionKind::CreateDirectory,
            ActionKind::CopyAToB,
            ActionKind::CopyBToA,
            ActionKind::ReplaceAToB,
            ActionKind::ReplaceBToA,
            ActionKind::DeleteFromA,
            ActionKind::DeleteFromB,
            ActionKind::Skip,
            ActionKind::Conflict,
            ActionKind::KeepBoth,
        ] {
            assert_eq!(ActionKind::from_db(kind.as_db()), kind, "{}", kind.as_db());
        }
    }

    #[test]
    fn copy_a_to_b_is_actionable_not_unsupported() {
        assert!(ActionKind::CopyAToB.is_actionable());
        assert!(!ActionKind::CopyAToB.is_unsupported_execution());
        assert!(!ActionKind::Conflict.is_actionable());
        assert!(ActionKind::Conflict.is_unsupported_execution());
        assert!(ActionKind::KeepBoth.is_actionable());
        assert!(!ActionKind::KeepBoth.is_unsupported_execution());
    }
}

/// Một mục trong plan (tương ứng một comparison_key).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanItem {
    pub id: String,
    pub plan_id: String,
    pub relative_path: String,
    pub comparison_key: String,
    pub action: ActionKind,
    pub reason: String,
    pub source_side: Option<ScanSide>,
    pub destination_side: Option<ScanSide>,
    pub source_size: Option<i64>,
    pub destination_size: Option<i64>,
    pub source_modified_ns: Option<i64>,
    pub destination_modified_ns: Option<i64>,
    pub source_hash: Option<String>,
    pub destination_hash: Option<String>,
    pub selected: bool,
    pub risk_level: String,
    pub sequence_no: i64,
}

/// Bản ghi plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanRecord {
    pub id: String,
    pub scan_id: String,
    pub profile_id: String,
    pub status: String,
    pub created_at: i64,
    pub source_revision: Option<String>,
    pub selected_count: i64,
    pub total_copy_bytes: i64,
}

/// Tóm tắt plan để UI hiển thị nhanh.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanSummary {
    pub plan_id: String,
    pub total_items: u64,
    pub selected_items: u64,
    pub total_copy_bytes: u64,
    pub by_action: HashMap<String, u64>,
    pub by_risk: HashMap<String, u64>,
}

/// Sự kiện tiến trình tạo plan.
#[derive(Debug, Clone, Serialize)]
pub struct PlanProgressEvent {
    pub plan_id: String,
    pub items_processed: u64,
    pub elapsed_ms: u64,
}

/// Sự kiện kết thúc tạo plan.
#[derive(Debug, Clone, Serialize)]
pub struct PlanFinishedEvent {
    pub plan_id: String,
    pub status: String,
    pub total_items: u64,
    pub selected_items: u64,
    pub total_copy_bytes: u64,
    pub duration_ms: u64,
    pub error_message: Option<String>,
}

/// Kết quả trả về ngay khi bắt đầu tạo plan.
#[derive(Debug, Clone, Serialize)]
pub struct PlanBuildResult {
    pub plan_id: String,
}

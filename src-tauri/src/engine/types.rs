use serde::{Deserialize, Serialize};

/// Trạng thái của một action (06-Sync §12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionStatus {
    Pending,
    Running,
    Prepared,
    Copied,
    Verified,
    Committed,
    Failed,
    Cancelled,
}

/// Bản ghi phiên đồng bộ.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSessionRow {
    pub id: String,
    pub profile_id: String,
    pub plan_id: String,
    pub status: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub processed_items: i64,
    pub success_items: i64,
    pub failed_items: i64,
    pub skipped_items: i64,
    pub processed_bytes: i64,
    pub error_summary: Option<String>,
    pub app_version: String,
}

/// Bản ghi một action đã thực thi.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncActionRow {
    pub id: String,
    pub session_id: String,
    pub plan_item_id: String,
    pub sequence_no: i64,
    pub status: String,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
    pub source_path: Option<String>,
    pub destination_path: Option<String>,
    pub temp_path: Option<String>,
    pub backup_path: Option<String>,
    pub bytes_copied: i64,
    pub source_hash: Option<String>,
    pub destination_hash: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub retry_count: i64,
}

/// Thông tin một phiên bị gián đoạn (cần người dùng xử lý) — 07-Safety §6.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoverySessionInfo {
    pub session: SyncSessionRow,
    pub profile_name: String,
}

/// Sự kiện tiến trình chạy đồng bộ.
#[derive(Debug, Clone, Serialize)]
pub struct SyncProgressEvent {
    pub session_id: String,
    pub processed: u64,
    pub success: u64,
    pub failed: u64,
    pub skipped: u64,
    pub bytes_copied: u64,
    pub current_path: String,
    pub elapsed_ms: u64,
}

/// Sự kiện kết thúc chạy đồng bộ.
#[derive(Debug, Clone, Serialize)]
pub struct SyncFinishedEvent {
    pub session_id: String,
    pub status: String,
    pub processed: u64,
    pub success: u64,
    pub failed: u64,
    pub skipped: u64,
    pub bytes_copied: u64,
    pub duration_ms: u64,
    pub error_message: Option<String>,
}

/// Kết quả trả về ngay khi bắt đầu chạy đồng bộ.
#[derive(Debug, Clone, Serialize)]
pub struct SyncStartResult {
    pub session_id: String,
}

/// Sự kiện tiến trình khôi phục (rollback) một phiên đồng bộ.
#[derive(Debug, Clone, Serialize)]
pub struct RollbackProgressEvent {
    pub session_id: String,
    pub processed: u64,
    pub restored: u64,
    pub removed: u64,
    pub failed: u64,
    pub elapsed_ms: u64,
}

/// Sự kiện kết thúc khôi phục (rollback) một phiên đồng bộ.
#[derive(Debug, Clone, Serialize)]
pub struct RollbackFinishedEvent {
    pub session_id: String,
    pub status: String,
    pub processed: u64,
    pub restored: u64,
    pub removed: u64,
    pub failed: u64,
    pub duration_ms: u64,
    pub error_message: Option<String>,
}

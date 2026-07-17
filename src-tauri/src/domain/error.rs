use serde::Serialize;
use std::path::PathBuf;

/// Mức độ nghiêm trọng của lỗi, phục vụ quyết định UI và log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Severity {
    Info,
    Warning,
    Error,
    Critical,
}

/// Lỗi nghiệp vụ của ứng dụng. Mọi lỗi đều có code ổn định, message kỹ thuật,
/// message thân thiện (tiếng Việt), path liên quan, khả năng retry và severity.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Đường dẫn không hợp lệ: {0}")]
    InvalidPath(String),

    #[error("Hai thư mục không được nằm lồng nhau")]
    NestedFolders,

    #[error("Không đủ quyền truy cập: {0}")]
    PermissionDenied(String),

    #[error("Thiếu thư mục nguồn: {0}")]
    SourceMissing(String),

    #[error("Thiếu thư mục đích: {0}")]
    DestinationMissing(String),

    #[error("Ổ đĩa đã đầy")]
    DiskFull,

    #[error("File đang bị khóa bởi tiến trình khác: {0}")]
    FileLocked(String),

    #[error("Đường dẫn quá dài: {0}")]
    PathTooLong(String),

    #[error("Lỗi đọc/ghi: {0}")]
    Io(#[from] std::io::Error),

    #[error("Lỗi cơ sở dữ liệu: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("Tác vụ đã bị hủy")]
    Cancelled,

    #[error("Phát hiện xung đột: {0}")]
    Conflict(String),

    #[error("Kế hoạch đã cũ, cần quét lại")]
    PlanStale,

    #[error("Xác minh thất bại: {0}")]
    VerificationFailed(String),

    #[error("Profile không tồn tại: {0}")]
    ProfileNotFound(String),

    #[error("Tên profile đã tồn tại")]
    ProfileNameTaken,

    #[error("Lỗi không xác định: {0}")]
    Internal(String),

    #[error("Lỗi tuần tự hóa: {0}")]
    Serialization(#[from] serde_json::Error),
}

impl AppError {
    /// Code ổn định, dùng cho mapping và telemetry.
    pub fn code(&self) -> &'static str {
        match self {
            AppError::InvalidPath(_) => "INVALID_PATH",
            AppError::NestedFolders => "NESTED_FOLDERS",
            AppError::PermissionDenied(_) => "PERMISSION_DENIED",
            AppError::SourceMissing(_) => "SOURCE_MISSING",
            AppError::DestinationMissing(_) => "DESTINATION_MISSING",
            AppError::DiskFull => "DISK_FULL",
            AppError::FileLocked(_) => "FILE_LOCKED",
            AppError::PathTooLong(_) => "PATH_TOO_LONG",
            AppError::Io(_) => "IO_ERROR",
            AppError::Database(_) => "DATABASE_ERROR",
            AppError::Cancelled => "CANCELLED",
            AppError::Conflict(_) => "CONFLICT",
            AppError::PlanStale => "PLAN_STALE",
            AppError::VerificationFailed(_) => "VERIFICATION_FAILED",
            AppError::ProfileNotFound(_) => "PROFILE_NOT_FOUND",
            AppError::ProfileNameTaken => "PROFILE_NAME_TAKEN",
            AppError::Internal(_) => "INTERNAL",
            AppError::Serialization(_) => "SERIALIZATION",
        }
    }

    /// Message thân thiện tiếng Việt cho người dùng.
    pub fn user_message_vi(&self) -> String {
        match self {
            AppError::InvalidPath(p) => format!("Đường dẫn không hợp lệ: {p}"),
            AppError::NestedFolders => "Hai thư mục không được nằm lồng nhau.".to_string(),
            AppError::PermissionDenied(p) => format!("Không đủ quyền truy cập: {p}"),
            AppError::SourceMissing(p) => format!("Thiếu thư mục nguồn: {p}"),
            AppError::DestinationMissing(p) => format!("Thiếu thư mục đích: {p}"),
            AppError::DiskFull => "Ổ đĩa đã đầy, không đủ dung lượng.".to_string(),
            AppError::FileLocked(p) => format!("File đang bị khóa: {p}"),
            AppError::PathTooLong(p) => format!("Đường dẫn quá dài: {p}"),
            AppError::Io(e) => format!("Lỗi đọc/ghi: {e}"),
            AppError::Database(e) => format!("Lỗi cơ sở dữ liệu: {e}"),
            AppError::Cancelled => "Tác vụ đã bị hủy.".to_string(),
            AppError::Conflict(p) => format!("Phát hiện xung đột: {p}"),
            AppError::PlanStale => "Kế hoạch đã cũ, vui lòng quét lại.".to_string(),
            AppError::VerificationFailed(p) => format!("Xác minh thất bại: {p}"),
            AppError::ProfileNotFound(p) => format!("Không tìm thấy profile: {p}"),
            AppError::ProfileNameTaken => "Tên profile đã tồn tại.".to_string(),
            AppError::Internal(p) => format!("Lỗi hệ thống: {p}"),
            AppError::Serialization(_) => "Lỗi tuần tự hóa dữ liệu.".to_string(),
        }
    }

    /// Có nên tự động retry không.
    pub fn retryable(&self) -> bool {
        matches!(
            self,
            AppError::FileLocked(_) | AppError::Io(_) | AppError::Database(_)
        )
    }

    pub fn severity(&self) -> Severity {
        match self {
            AppError::Cancelled => Severity::Info,
            AppError::NestedFolders
            | AppError::ProfileNameTaken
            | AppError::PlanStale
            | AppError::Conflict(_) => Severity::Warning,
            AppError::DiskFull | AppError::FileLocked(_) | AppError::PermissionDenied(_) => {
                Severity::Error
            }
            AppError::Database(_) | AppError::VerificationFailed(_) | AppError::Internal(_) => {
                Severity::Critical
            }
            AppError::Serialization(_) => Severity::Error,
            _ => Severity::Error,
        }
    }

    pub fn path(&self) -> Option<&PathBuf> {
        None
    }
}

/// Ánh xạ lỗi thành payload JSON trả về frontend.
#[derive(Debug, Serialize)]
pub struct AppErrorPayload {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub severity: Severity,
}

impl From<AppError> for AppErrorPayload {
    fn from(e: AppError) -> Self {
        AppErrorPayload {
            code: e.code().to_string(),
            message: e.user_message_vi(),
            retryable: e.retryable(),
            severity: e.severity(),
        }
    }
}

/// Kết quả trả về chuẩn cho command: thành công hoặc lỗi mapped.
#[allow(dead_code)]
pub type AppResult<T> = Result<T, AppError>;

/// Chuyển AppError thành String để Tauri trả về (kèm message tiếng Việt).
impl From<AppError> for String {
    fn from(e: AppError) -> Self {
        e.user_message_vi()
    }
}

/// Ánh xạ lỗi thành InvokeError có cấu trúc (JSON) để frontend xử lý nhất quán.
impl From<AppError> for tauri::ipc::InvokeError {
    fn from(e: AppError) -> Self {
        let payload = AppErrorPayload::from(e);
        let value = serde_json::to_value(payload)
            .unwrap_or(serde_json::Value::String("Lỗi không xác định".into()));
        tauri::ipc::InvokeError::from(value)
    }
}

use serde::{Deserialize, Serialize};

/// Bên được quét: A (nguồn) hoặc B (đích).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScanSide {
    A,
    B,
}

impl ScanSide {
    pub fn as_db(&self) -> &'static str {
        match self {
            ScanSide::A => "A",
            ScanSide::B => "B",
        }
    }
}

/// Loại entry trong thư mục (05-Scanning §11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryType {
    RegularFile,
    Directory,
    Symlink,
    Other,
}

impl EntryType {
    pub fn as_db(&self) -> &'static str {
        match self {
            EntryType::RegularFile => "file",
            EntryType::Directory => "dir",
            EntryType::Symlink => "symlink",
            EntryType::Other => "other",
        }
    }

    pub fn from_db(s: &str) -> EntryType {
        match s {
            "dir" => EntryType::Directory,
            "symlink" => EntryType::Symlink,
            "other" => EntryType::Other,
            _ => EntryType::RegularFile,
        }
    }
}

/// Một entry đã quét (metadata, chưa hash).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanEntry {
    pub side: ScanSide,
    pub relative_path: String,
    pub comparison_key: String,
    pub absolute_path: String,
    pub entry_type: EntryType,
    pub size_bytes: Option<i64>,
    pub modified_ns: Option<i64>,
    pub created_ns: Option<i64>,
    pub readable: bool,
    #[serde(default)]
    pub error_code: Option<String>,
}

/// Bản ghi phiên quét.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSession {
    pub id: String,
    pub profile_id: String,
    pub status: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub files_a: i64,
    pub files_b: i64,
    pub bytes_a: i64,
    pub bytes_b: i64,
    pub warning_count: i64,
    pub error_count: i64,
}

/// Sự kiện tiến trình quét, phát định kỳ (05-Scanning §13).
#[derive(Debug, Clone, Serialize)]
pub struct ScanProgressEvent {
    pub scan_id: String,
    pub side: ScanSide,
    pub files_scanned: u64,
    pub bytes_scanned: u64,
    pub current_path: String,
    pub elapsed_ms: u64,
}

/// Sự kiện kết thúc quét (thành công / hủy / lỗi).
#[derive(Debug, Clone, Serialize)]
pub struct ScanFinishedEvent {
    pub scan_id: String,
    pub status: String,
    pub files_a: i64,
    pub files_b: i64,
    pub bytes_a: i64,
    pub bytes_b: i64,
    pub warning_count: i64,
    pub error_count: i64,
    pub duration_ms: u64,
    pub error_message: Option<String>,
}

/// Kết quả trả về ngay khi bắt đầu quét (scan chạy nền).
#[derive(Debug, Clone, Serialize)]
pub struct ScanStartResult {
    pub scan_id: String,
}

/// Thông tin tiến trình nội bộ truyền cho callback batch.
pub struct ProgressInfo {
    pub files_scanned: u64,
    pub bytes_scanned: u64,
    pub current_path: String,
}

use serde::{Deserialize, Serialize};

/// Chính sách xử lý xung đột (02-User-Flows §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    #[default]
    AskEveryTime,
    PreferA,
    PreferB,
    KeepBoth,
    NewerWins,
}

/// Chính sách xóa (01-Product-Requirements §5.1). MVP mặc định Keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeletePolicy {
    /// Không xóa tự động (MVP).
    #[default]
    Keep,
    /// Xóa theo mirror (Pha 7).
    Mirror,
    /// Hỏi từng lần.
    Ask,
}

/// Chính sách xác minh sau copy (01-Product-Requirements §5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerifyPolicy {
    /// Không xác minh (nhanh nhất).
    None,
    /// So kích thước.
    #[default]
    Size,
    /// So hash BLAKE3 (an toàn nhất).
    Hash,
}

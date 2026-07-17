use serde::{Deserialize, Serialize};

/// Chế độ đồng bộ (theo 02-User-Flows §4). MVP chỉ dùng UpdateAToB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncMode {
    /// Chỉ sao chép file mới hoặc mới hơn A→B. Mặc định MVP.
    #[default]
    UpdateAToB,
    /// B giống hết A, có xóa ở B. Cảnh báo mạnh (Pha 7).
    MirrorAToB,
    /// Đồng bộ hai chiều. Cần snapshot (Pha 8).
    TwoWay,
    /// Chỉ copy file chưa có ở đích.
    CopyMissingOnly,
    /// Chỉ quét và báo khác biệt, không thay đổi.
    VerifyOnly,
}

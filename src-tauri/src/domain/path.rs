#![allow(dead_code)]
// Module này là khối xây dựng cho Pha 2 (Scanner). Một số hàm/method
// mới dùng ở Pha 2 nên tạm cho phép dead_code để clippy sạch ở Pha 0/1.

use crate::domain::error::AppError;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Đường dẫn tương đối đã chuẩn hóa, dùng làm key so sánh giữa hai bên A/B.
///
/// Yêu cầu (theo 03-Technical-Architecture §9):
/// - Không chứa `..`
/// - Không absolute
/// - Không rỗng
/// - Chuẩn hóa separator thành `/`
/// - Giữ nguyên tên hiển thị gốc nếu cần (display_path)
/// - Có comparison_key phục vụ so sánh (có thể case-fold theo filesystem)
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NormalizedRelativePath {
    /// Chuỗi chuẩn hóa, separator `/`, luôn relative.
    normalized: String,
    /// Tên hiển thị gốc (giữ case gốc trên disk).
    display: String,
}

impl NormalizedRelativePath {
    /// Phân tích một đường dẫn tuyệt đối/relative thành relative path an toàn.
    /// `base` là thư mục gốc để cắt (ví dụ folder A).
    pub fn from_absolute(path: &Path, base: &Path) -> Result<Self, AppError> {
        let rel = path.strip_prefix(base).map_err(|_| {
            AppError::InvalidPath(format!(
                "{} không nằm trong {}",
                path.display(),
                base.display()
            ))
        })?;
        Self::from_relative_str(&rel.to_string_lossy())
    }

    /// Phân tích chuỗi relative thô.
    pub fn from_relative_str(raw: &str) -> Result<Self, AppError> {
        if raw.is_empty() {
            return Err(AppError::InvalidPath("đường dẫn rỗng".into()));
        }
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(AppError::InvalidPath(
                "đường dẫn chỉ gồm khoảng trắng".into(),
            ));
        }

        // Từ chối absolute (Windows và Unix).
        let expanded = if trimmed.contains('\\') {
            trimmed.replace('\\', "/")
        } else {
            trimmed.to_string()
        };
        if expanded.starts_with('/')
            || expanded.starts_with("./")
            || expanded == "."
            || is_windows_abs(&expanded)
        {
            return Err(AppError::InvalidPath(format!(
                "'{expanded}' không được là đường dẫn tuyệt đối"
            )));
        }

        // Từ chối `..` (không cho thoát khỏi root).
        if expanded.split('/').any(|seg| seg == "..") {
            return Err(AppError::InvalidPath(
                "đường dẫn chứa '..', không được nằm ngoài thư mục gốc".into(),
            ));
        }

        // Bỏ dấu `/` đầu/cuối dư thừa và segment rỗng.
        let normalized: Vec<&str> = expanded.split('/').filter(|s| !s.is_empty()).collect();
        if normalized.is_empty() {
            return Err(AppError::InvalidPath("đường dẫn rỗng sau chuẩn hóa".into()));
        }

        let normalized_str = normalized.join("/");
        Ok(NormalizedRelativePath {
            normalized: normalized_str.clone(),
            display: normalized_str,
        })
    }

    /// Key so sánh: trên Windows nên case-insensitive. Giữ nguyên trên Unix.
    pub fn comparison_key(&self) -> String {
        if cfg!(windows) {
            self.normalized.to_lowercase()
        } else {
            self.normalized.clone()
        }
    }

    pub fn as_str(&self) -> &str {
        &self.normalized
    }

    pub fn display(&self) -> &str {
        &self.display
    }

    pub fn parent(&self) -> Option<NormalizedRelativePath> {
        let idx = self.normalized.rfind('/')?;
        Some(NormalizedRelativePath {
            normalized: self.normalized[..idx].to_string(),
            display: self.normalized[..idx].to_string(),
        })
    }

    pub fn file_name(&self) -> &str {
        match self.normalized.rfind('/') {
            Some(i) => &self.normalized[i + 1..],
            None => &self.normalized,
        }
    }
}

fn is_windows_abs(path: &str) -> bool {
    // d:\... hoặc D:/...
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        return true;
    }
    // \\server\share
    path.starts_with("\\\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_simple_relative() {
        let p = NormalizedRelativePath::from_relative_str("docs/report.pdf").unwrap();
        assert_eq!(p.as_str(), "docs/report.pdf");
    }

    #[test]
    fn normalizes_backslash() {
        let p = NormalizedRelativePath::from_relative_str("docs\\report.pdf").unwrap();
        assert_eq!(p.as_str(), "docs/report.pdf");
    }

    #[test]
    fn rejects_double_dot() {
        assert!(NormalizedRelativePath::from_relative_str("docs/../etc").is_err());
    }

    #[test]
    fn rejects_absolute_unix() {
        assert!(NormalizedRelativePath::from_relative_str("/etc/passwd").is_err());
    }

    #[test]
    fn rejects_absolute_windows() {
        assert!(NormalizedRelativePath::from_relative_str("C:/Windows").is_err());
    }

    #[test]
    fn rejects_empty() {
        assert!(NormalizedRelativePath::from_relative_str("").is_err());
        assert!(NormalizedRelativePath::from_relative_str("   ").is_err());
    }

    #[test]
    fn strips_trailing_slash() {
        let p = NormalizedRelativePath::from_relative_str("docs/").unwrap();
        assert_eq!(p.as_str(), "docs");
    }
}

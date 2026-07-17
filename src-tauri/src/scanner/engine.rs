use crate::domain::error::AppError;
use crate::domain::exclude::ExcludeMatcher;
use crate::domain::path::NormalizedRelativePath;
use crate::scanner::types::{EntryType, ProgressInfo, ScanEntry, ScanSide};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use walkdir::{DirEntry, WalkDir};

/// Kích thước batch ghi DB mỗi lần (05-Scanning §12).
pub const BATCH_SIZE: usize = 1000;

/// Chuyển SystemTime thành nanoseconds từ epoch (None nếu trước epoch).
fn systemtime_to_ns(t: SystemTime) -> Option<i64> {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => Some(d.as_nanos() as i64),
        Err(_) => None,
    }
}

/// Kết quả quét một bên.
pub struct SideResult {
    pub file_count: u64,
    pub byte_count: u64,
    pub error_count: u64,
    pub warning_count: u64,
}

/// Scanner duyệt thư mục, đọc metadata, chuẩn hóa path và báo tiến trình.
/// Hỗ trợ hủy thông qua `Arc<AtomicBool>` và loại trừ theo quy tắc gitignore.
pub struct Scanner {
    follow_symlinks: bool,
    exclude: ExcludeMatcher,
    cancel: Arc<AtomicBool>,
}

impl Scanner {
    pub fn new(follow_symlinks: bool, exclude: ExcludeMatcher, cancel: Arc<AtomicBool>) -> Self {
        Scanner {
            follow_symlinks,
            exclude,
            cancel,
        }
    }

    /// Quét một bên. Gọi `on_batch` sau mỗi batch (để persist + phát sự kiện).
    /// Trả về thống kê bên đó, hoặc `AppError::Cancelled` nếu bị hủy giữa chừng.
    pub fn scan_side<F>(
        &self,
        base: &Path,
        side: ScanSide,
        mut on_batch: F,
    ) -> Result<SideResult, AppError>
    where
        F: FnMut(&[ScanEntry], ProgressInfo),
    {
        let mut batch: Vec<ScanEntry> = Vec::with_capacity(BATCH_SIZE);
        let mut file_count: u64 = 0;
        let mut byte_count: u64 = 0;
        let mut error_count: u64 = 0;
        let mut warning_count: u64 = 0;
        let mut current_path = String::new();

        let walker = WalkDir::new(base)
            .follow_links(self.follow_symlinks)
            .max_open(64)
            .into_iter()
            .filter_entry(|e| self.should_descend(e, base));

        for entry in walker {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(AppError::Cancelled);
            }

            let entry = match entry {
                Ok(e) => e,
                Err(err) => {
                    error_count += 1;
                    let path = err
                        .path()
                        .map(|p| p.display().to_string())
                        .unwrap_or_default();
                    tracing::warn!("quét lỗi tại {path}: {err}");
                    continue;
                }
            };

            if entry.depth() == 0 {
                continue; // bỏ qua chính thư mục gốc
            }

            let path = entry.path();
            let rel = match NormalizedRelativePath::from_absolute(path, base) {
                Ok(r) => r,
                Err(e) => {
                    warning_count += 1;
                    tracing::warn!("bỏ qua đường dẫn không chuẩn: {e}");
                    continue;
                }
            };
            if self.exclude.is_excluded(&rel) {
                continue;
            }

            let meta = match std::fs::symlink_metadata(path) {
                Ok(m) => m,
                Err(e) => {
                    error_count += 1;
                    warning_count += 1;
                    tracing::warn!("không đọc được metadata {}: {e}", path.display());
                    continue;
                }
            };

            let ft = meta.file_type();
            let (entry_type, size_bytes) = if ft.is_symlink() {
                (EntryType::Symlink, None)
            } else if ft.is_dir() {
                (EntryType::Directory, None)
            } else if ft.is_file() {
                let s = meta.len();
                file_count += 1;
                byte_count += s;
                (EntryType::RegularFile, Some(s as i64))
            } else {
                (EntryType::Other, None)
            };

            current_path = path.display().to_string();
            batch.push(ScanEntry {
                side,
                relative_path: rel.display().to_string(),
                comparison_key: rel.comparison_key(),
                absolute_path: current_path.clone(),
                entry_type,
                size_bytes,
                modified_ns: systemtime_to_ns(meta.modified().unwrap_or(UNIX_EPOCH)),
                created_ns: systemtime_to_ns(meta.created().unwrap_or(UNIX_EPOCH)),
                readable: true,
                error_code: None,
            });

            if batch.len() >= BATCH_SIZE {
                let progress = ProgressInfo {
                    files_scanned: file_count,
                    bytes_scanned: byte_count,
                    current_path: current_path.clone(),
                };
                on_batch(&batch, progress);
                batch.clear();
            }
        }

        if !batch.is_empty() {
            let progress = ProgressInfo {
                files_scanned: file_count,
                bytes_scanned: byte_count,
                current_path,
            };
            on_batch(&batch, progress);
            batch.clear();
        }

        Ok(SideResult {
            file_count,
            byte_count,
            error_count,
            warning_count,
        })
    }

    /// Quyết định có đi sâu vào thư mục không (loại trừ theo quy tắc).
    fn should_descend(&self, e: &DirEntry, base: &Path) -> bool {
        if e.depth() == 0 {
            return true;
        }
        match NormalizedRelativePath::from_absolute(e.path(), base) {
            Ok(r) => !self.exclude.is_excluded(&r),
            Err(_) => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::error::AppError;
    use crate::domain::exclude::ExcludeRule;
    use std::time::Instant;
    use std::fs;
    use std::path::PathBuf;

    fn temp_root() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("foldersync_test_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn scans_files_and_dirs() {
        let root = temp_root();
        fs::write(root.join("a.txt"), b"hello").unwrap();
        fs::create_dir(root.join("sub")).unwrap();
        fs::write(root.join("sub").join("b.txt"), b"world!!").unwrap();

        let cancel = Arc::new(AtomicBool::new(false));
        let scanner = Scanner::new(false, ExcludeMatcher::from_rules(&[]), cancel);
        let mut collected: Vec<ScanEntry> = Vec::new();
        let r = scanner
            .scan_side(&root, ScanSide::A, |e, _| {
                collected.extend_from_slice(e)
            })
            .unwrap();

        assert_eq!(r.file_count, 2);
        assert_eq!(collected.len(), 3); // 2 file + 1 thư mục
        assert!(collected.iter().any(|e| e.relative_path == "a.txt"));
        assert!(collected.iter().any(|e| e.relative_path == "sub/b.txt"));
        assert!(collected
            .iter()
            .any(|e| e.relative_path == "sub" && e.entry_type == EntryType::Directory));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn respects_exclude_rules() {
        let root = temp_root();
        fs::write(root.join("keep.txt"), b"x").unwrap();
        fs::create_dir(root.join("node_modules")).unwrap();
        fs::write(root.join("node_modules").join("skip.js"), b"y").unwrap();

        let cancel = Arc::new(AtomicBool::new(false));
        let scanner = Scanner::new(
            false,
            ExcludeMatcher::from_rules(&[ExcludeRule::new("node_modules/")]),
            cancel,
        );
        let mut collected: Vec<ScanEntry> = Vec::new();
        scanner
            .scan_side(&root, ScanSide::A, |e, _| {
                collected.extend_from_slice(e)
            })
            .unwrap();

        assert!(collected
            .iter()
            .all(|e| e.relative_path != "node_modules/skip.js"));
        assert!(collected.iter().any(|e| e.relative_path == "keep.txt"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn cancels_mid_scan() {
        let root = temp_root();
        for i in 0..2000u32 {
            fs::write(root.join(format!("f{i}.txt")), b"data").unwrap();
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let scanner = Scanner::new(false, ExcludeMatcher::from_rules(&[]), cancel.clone());
        let result = scanner.scan_side(&root, ScanSide::A, |_, _| {
            cancel.store(true, Ordering::Relaxed);
        });
        assert!(matches!(result, Err(AppError::Cancelled)));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn performance_100k_files() {
        let root = temp_root();
        let n: u32 = 100_000;
        for i in 0..n {
            fs::write(root.join(format!("file_{i}.bin")), b"0").unwrap();
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let scanner = Scanner::new(false, ExcludeMatcher::from_rules(&[]), cancel);
        let started = Instant::now();
        let r = scanner.scan_side(&root, ScanSide::A, |_, _| {}).unwrap();
        let elapsed = started.elapsed();
        println!("scan 100k files in {elapsed:?}");
        assert_eq!(r.file_count, n as u64);
        assert!(elapsed.as_secs() < 60, "quét 100k file quá chậm: {elapsed:?}");
        fs::remove_dir_all(&root).unwrap();
    }
}

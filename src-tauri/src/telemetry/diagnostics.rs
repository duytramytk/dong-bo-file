//! Log viewer và diagnostic bundle (13-Observability §8-9, GĐ6).
//! Không bao giờ đưa nội dung file của người dùng vào bundle; chỉ metadata,
//! cấu hình đã lọc và log ứng dụng (tùy chọn ẩn đường dẫn tuyệt đối).

use crate::app_state::log_dir;
use crate::domain::error::AppError;
use crate::telemetry::logging::LOG_PREFIX;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Danh sách file log hiện có, mới nhất trước.
pub fn log_files() -> Vec<PathBuf> {
    let dir = log_dir();
    let mut files: Vec<PathBuf> = match std::fs::read_dir(&dir) {
        Ok(rd) => rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.file_name()
                        .and_then(|n| n.to_str())
                        .map(|n| n.starts_with(LOG_PREFIX))
                        .unwrap_or(false)
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    // Tên file có dạng foldersync.YYYY-MM-DD.log nên sắp theo tên là theo ngày.
    files.sort();
    files.reverse();
    files
}

/// Đọc `max_lines` dòng cuối của log mới nhất (cho log viewer).
pub fn tail_log(max_lines: usize) -> Vec<String> {
    let Some(latest) = log_files().into_iter().next() else {
        return Vec::new();
    };
    let content = std::fs::read_to_string(&latest).unwrap_or_default();
    let lines: Vec<&str> = content.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].iter().map(|s| s.to_string()).collect()
}

/// Xóa các file log đã xoay vòng (giữ lại file đang mở nếu OS khóa).
/// Không xóa được file đang ghi là bình thường — bỏ qua lỗi.
pub fn clear_logs() -> usize {
    let mut removed = 0;
    for p in log_files() {
        if std::fs::remove_file(&p).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Ẩn thông tin nhạy cảm trong một dòng: thay `C:\Users\<name>` bằng
/// `C:\Users\<user>` và home directory hiện tại bằng `<home>`.
pub fn redact_line(line: &str) -> String {
    let mut out = line.to_string();
    if let Some(home) = home_dir() {
        let home_str = home.to_string_lossy();
        if !home_str.is_empty() {
            out = out.replace(home_str.as_ref(), "<home>");
        }
    }
    redact_users_path(&out)
}

/// Thay thế mẫu `<drive>:\Users\<name>` (không phân biệt hoa thường ở "Users")
/// bằng `\Users\<user>` để không lộ tên đăng nhập.
fn redact_users_path(input: &str) -> String {
    let lower = input.to_lowercase();
    let mut result = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < input.len() {
        if let Some(pos) = lower[i..].find("\\users\\") {
            let abs = i + pos;
            result.push_str(&input[i..abs]);
            result.push_str("\\Users\\<user>");
            // Bỏ qua "\\users\\" + tên người dùng cho tới dấu `\` kế tiếp.
            let after = abs + "\\users\\".len();
            let mut j = after;
            while j < bytes.len() && bytes[j] != b'\\' {
                j += 1;
            }
            i = j;
        } else {
            result.push_str(&input[i..]);
            break;
        }
    }
    result
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

/// Phiên bản schema hiện tại (migration mới nhất đã áp dụng).
fn schema_version(conn: &rusqlite::Connection) -> String {
    conn.query_row(
        "SELECT version FROM schema_migrations ORDER BY version DESC LIMIT 1",
        [],
        |r| r.get::<_, String>(0),
    )
    .unwrap_or_else(|_| "unknown".to_string())
}

/// Bản tóm tắt profile đã lọc (không lộ đường dẫn tuyệt đối nếu redact).
fn sanitized_config(conn: &rusqlite::Connection, redact: bool) -> String {
    let mut rows: Vec<serde_json::Value> = Vec::new();
    if let Ok(mut stmt) = conn.prepare(
        "SELECT name, folder_a, folder_b, sync_mode, conflict_policy, delete_policy, verify_policy
         FROM sync_profiles ORDER BY name",
    ) {
        let mapped = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
            ))
        });
        if let Ok(iter) = mapped {
            for row in iter.flatten() {
                let (name, fa, fb, mode, conflict, del, verify) = row;
                let fmt = |p: String| if redact { redact_line(&p) } else { p };
                rows.push(serde_json::json!({
                    "name": name,
                    "folder_a": fmt(fa),
                    "folder_b": fmt(fb),
                    "sync_mode": mode,
                    "conflict_policy": conflict,
                    "delete_policy": del,
                    "verify_policy": verify,
                }));
            }
        }
    }
    serde_json::to_string_pretty(&serde_json::json!({ "profiles": rows }))
        .unwrap_or_else(|_| "{}".to_string())
}

/// Tóm tắt các phiên gần đây (chỉ số liệu, không đường dẫn file người dùng).
fn error_summary(conn: &rusqlite::Connection) -> String {
    let mut out = String::from("session_id,status,failed,skipped,finished_at\n");
    if let Ok(mut stmt) = conn.prepare(
        "SELECT id, status, failed_items, skipped_items, finished_at
         FROM sync_sessions ORDER BY started_at DESC LIMIT 50",
    ) {
        let mapped = stmt.query_map([], |r| {
            Ok(format!(
                "{},{},{},{},{}",
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<i64>>(4)?.unwrap_or(0),
            ))
        });
        if let Ok(iter) = mapped {
            for line in iter.flatten() {
                out.push_str(&line);
                out.push('\n');
            }
        }
    }
    out
}

/// Tạo file ZIP diagnostic bundle tại `out_zip`. `redact` bật thì ẩn đường dẫn.
pub fn build_bundle(
    conn: &rusqlite::Connection,
    out_zip: &Path,
    redact: bool,
) -> Result<(), AppError> {
    if let Some(parent) = out_zip.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(out_zip)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts: zip::write::FileOptions<()> =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let meta = serde_json::json!({
        "app_version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "schema_version": schema_version(conn),
        "generated_at": crate::database::migrations::now_ms(),
        "redacted": redact,
    });

    fn write_entry(
        zip: &mut zip::ZipWriter<std::fs::File>,
        opts: zip::write::FileOptions<()>,
        name: &str,
        data: &str,
    ) -> Result<(), AppError> {
        zip.start_file(name, opts)
            .map_err(|e| AppError::Internal(format!("tạo entry {name}: {e}")))?;
        zip.write_all(data.as_bytes())
            .map_err(|e| AppError::Internal(format!("ghi {name}: {e}")))?;
        Ok(())
    }

    write_entry(
        &mut zip,
        opts,
        "meta.json",
        &serde_json::to_string_pretty(&meta).unwrap_or_default(),
    )?;
    write_entry(&mut zip, opts, "config.json", &sanitized_config(conn, redact))?;
    write_entry(&mut zip, opts, "error_summary.csv", &error_summary(conn))?;

    for path in log_files() {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("log")
            .to_string();
        let raw = std::fs::read_to_string(&path).unwrap_or_default();
        let content = if redact {
            raw.lines()
                .map(redact_line)
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            raw
        };
        write_entry(&mut zip, opts, &format!("logs/{name}"), &content)?;
    }

    zip.finish()
        .map_err(|e| AppError::Internal(format!("đóng zip: {e}")))?;
    Ok(())
}

/// Kết quả tail log trả về frontend (không dùng để hiển thị file người dùng).
#[derive(Debug, serde::Serialize)]
pub struct LogTail {
    pub lines: Vec<String>,
    pub log_dir: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_users_path_hides_username() {
        let s = redact_users_path("copy C:\\Users\\John\\Docs\\a.txt to D:\\bak");
        assert_eq!(s, "copy C:\\Users\\<user>\\Docs\\a.txt to D:\\bak");
    }

    #[test]
    fn redact_users_path_case_insensitive_and_multiple() {
        let s = redact_users_path("c:\\users\\alice\\x and E:\\USERS\\bob\\y");
        assert_eq!(s, "c:\\Users\\<user>\\x and E:\\Users\\<user>\\y");
    }

    #[test]
    fn redact_users_path_no_match_unchanged() {
        let s = redact_users_path("no user paths here D:\\data\\file");
        assert_eq!(s, "no user paths here D:\\data\\file");
    }

    #[test]
    fn build_bundle_writes_zip_with_core_entries() {
        let dir = std::env::temp_dir().join(format!("fs_diag_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("t.db");
        let mut conn = crate::database::connection::open_database(&db).unwrap();
        crate::database::migrations::run_migrations(&mut conn).unwrap();

        let out = dir.join("bundle.zip");
        build_bundle(&conn, &out, true).unwrap();
        assert!(out.exists());

        let f = std::fs::File::open(&out).unwrap();
        let mut archive = zip::ZipArchive::new(f).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        assert!(names.contains(&"meta.json".to_string()));
        assert!(names.contains(&"config.json".to_string()));
        assert!(names.contains(&"error_summary.csv".to_string()));

        std::fs::remove_dir_all(&dir).ok();
    }
}

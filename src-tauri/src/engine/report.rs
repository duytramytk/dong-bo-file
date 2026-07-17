//! Kết xuất báo cáo phiên đồng bộ (JSON/CSV) — GĐ6 diagnostics.
//! Phần dựng nội dung là thuần (không I/O) để dễ kiểm thử.
use crate::engine::types::{SyncActionRow, SyncSessionRow};
use serde::Serialize;

/// Định dạng xuất báo cáo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportFormat {
    Json,
    Csv,
}

impl ReportFormat {
    pub fn from_str(s: &str) -> ReportFormat {
        match s.to_ascii_lowercase().as_str() {
            "csv" => ReportFormat::Csv,
            _ => ReportFormat::Json,
        }
    }
}

#[derive(Serialize)]
struct ReportEnvelope<'a> {
    session: &'a SyncSessionRow,
    actions: &'a [SyncActionRow],
}

/// Bọc một giá trị CSV: escape dấu ngoặc kép, bọc trong "" nếu chứa ký tự đặc biệt.
fn csv_field(s: &str) -> String {
    if s.contains(['"', ',', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn opt(s: &Option<String>) -> String {
    csv_field(s.as_deref().unwrap_or(""))
}

/// Dựng nội dung CSV cho danh sách action (thuần, có test).
pub fn actions_to_csv(actions: &[SyncActionRow]) -> String {
    let mut out = String::from(
        "sequence_no,status,source_path,destination_path,bytes_copied,error_code,error_message\n",
    );
    for a in actions {
        out.push_str(&format!(
            "{},{},{},{},{},{},{}\n",
            a.sequence_no,
            csv_field(&a.status),
            opt(&a.source_path),
            opt(&a.destination_path),
            a.bytes_copied,
            opt(&a.error_code),
            opt(&a.error_message),
        ));
    }
    out
}

/// Dựng nội dung báo cáo theo định dạng yêu cầu.
pub fn build_report(
    session: &SyncSessionRow,
    actions: &[SyncActionRow],
    format: ReportFormat,
) -> Result<String, serde_json::Error> {
    match format {
        ReportFormat::Csv => Ok(actions_to_csv(actions)),
        ReportFormat::Json => {
            serde_json::to_string_pretty(&ReportEnvelope { session, actions })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action(seq: i64, status: &str, err: Option<&str>) -> SyncActionRow {
        SyncActionRow {
            id: "a".into(),
            session_id: "s".into(),
            plan_item_id: "p".into(),
            sequence_no: seq,
            status: status.into(),
            started_at: None,
            finished_at: None,
            source_path: Some("A/x.txt".into()),
            destination_path: Some("B/x.txt".into()),
            temp_path: None,
            backup_path: None,
            bytes_copied: 123,
            source_hash: None,
            destination_hash: None,
            error_code: err.map(|e| e.into()),
            error_message: err.map(|_| "chi tiết".into()),
            retry_count: 0,
        }
    }

    #[test]
    fn csv_has_header_and_rows() {
        let csv = actions_to_csv(&[action(1, "committed", None)]);
        assert!(csv.starts_with("sequence_no,status,"));
        assert!(csv.contains("1,committed,A/x.txt,B/x.txt,123,,"));
    }

    #[test]
    fn csv_escapes_commas_and_quotes() {
        let mut a = action(2, "failed", Some("IO_ERROR"));
        a.error_message = Some("lỗi, có \"ngoặc\"".into());
        let csv = actions_to_csv(&[a]);
        assert!(csv.contains("\"lỗi, có \"\"ngoặc\"\"\""));
    }

    #[test]
    fn format_from_str_defaults_to_json() {
        assert_eq!(ReportFormat::from_str("csv"), ReportFormat::Csv);
        assert_eq!(ReportFormat::from_str("CSV"), ReportFormat::Csv);
        assert_eq!(ReportFormat::from_str("json"), ReportFormat::Json);
        assert_eq!(ReportFormat::from_str("anything"), ReportFormat::Json);
    }
}

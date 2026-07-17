//! Đánh giá mức độ nguy hiểm của một plan trước khi chạy (07-Safety §10).
//! Thuần (không I/O) để dễ kiểm thử; command chỉ nạp dữ liệu rồi gọi hàm này.
use crate::planner::types::{ActionKind, PlanItem};
use serde::Serialize;

/// Ngưỡng cảnh báo, cấu hình được (07-Safety §10). Mặc định theo spec.
#[derive(Debug, Clone, Copy)]
pub struct RiskThresholds {
    pub max_deletes: u64,
    pub max_delete_ratio: f64,
    pub max_overwrite_bytes: u64,
    pub max_change_ratio: f64,
}

impl Default for RiskThresholds {
    fn default() -> Self {
        Self {
            max_deletes: 100,
            max_delete_ratio: 0.05,
            max_overwrite_bytes: 1024 * 1024 * 1024,
            max_change_ratio: 0.5,
        }
    }
}

/// Một cảnh báo nguy hiểm với code ổn định để frontend dịch.
/// `actual`/`threshold` dùng cùng đơn vị theo `code` (số file, %, hoặc byte).
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct RiskWarning {
    pub code: String,
    pub actual: u64,
    pub threshold: u64,
}

/// Kết quả đánh giá nguy hiểm của plan.
#[derive(Debug, Clone, Serialize, Default, PartialEq, Eq)]
pub struct RiskAssessment {
    pub delete_count: u64,
    pub overwrite_bytes: u64,
    pub change_count: u64,
    pub total_items: u64,
    pub warnings: Vec<RiskWarning>,
}

impl RiskAssessment {
    /// Có cảnh báo nào cần người dùng xác nhận trước khi chạy không.
    #[allow(dead_code)] // Dùng từ UI/API khi cần; giữ API risk rõ ràng.
    pub fn requires_confirmation(&self) -> bool {
        !self.warnings.is_empty()
    }
}

/// Đánh giá nguy hiểm dựa trên các mục plan ĐÃ CHỌN (đã lọc selected).
/// `total_items` là tổng số mục so sánh trong plan (mẫu số cho các tỉ lệ).
pub fn assess_plan_risk(
    selected_items: &[PlanItem],
    total_items: u64,
    thresholds: RiskThresholds,
) -> RiskAssessment {
    let mut a = RiskAssessment {
        total_items,
        ..Default::default()
    };
    for it in selected_items {
        match it.action {
            ActionKind::DeleteFromA | ActionKind::DeleteFromB => a.delete_count += 1,
            ActionKind::ReplaceAToB | ActionKind::ReplaceBToA => {
                a.overwrite_bytes += it.source_size.unwrap_or(0).max(0) as u64;
            }
            _ => {}
        }
        if it.action.is_actionable() {
            a.change_count += 1;
        }
    }

    if a.delete_count > thresholds.max_deletes {
        a.warnings.push(RiskWarning {
            code: "delete_count".into(),
            actual: a.delete_count,
            threshold: thresholds.max_deletes,
        });
    }
    if total_items > 0 {
        let ratio = a.delete_count as f64 / total_items as f64;
        if ratio > thresholds.max_delete_ratio {
            a.warnings.push(RiskWarning {
                code: "delete_ratio".into(),
                actual: (ratio * 100.0).round() as u64,
                threshold: (thresholds.max_delete_ratio * 100.0).round() as u64,
            });
        }
    }
    if a.overwrite_bytes > thresholds.max_overwrite_bytes {
        a.warnings.push(RiskWarning {
            code: "overwrite_bytes".into(),
            actual: a.overwrite_bytes,
            threshold: thresholds.max_overwrite_bytes,
        });
    }
    if total_items > 0 {
        let ratio = a.change_count as f64 / total_items as f64;
        if ratio > thresholds.max_change_ratio {
            a.warnings.push(RiskWarning {
                code: "change_ratio".into(),
                actual: (ratio * 100.0).round() as u64,
                threshold: (thresholds.max_change_ratio * 100.0).round() as u64,
            });
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::types::ActionKind;

    fn item(action: ActionKind, size: Option<i64>) -> PlanItem {
        PlanItem {
            id: "x".into(),
            plan_id: "p".into(),
            relative_path: "f".into(),
            comparison_key: "f".into(),
            action,
            reason: String::new(),
            source_side: None,
            destination_side: None,
            source_size: size,
            destination_size: None,
            source_modified_ns: None,
            destination_modified_ns: None,
            source_hash: None,
            destination_hash: None,
            selected: true,
            risk_level: "low".into(),
            sequence_no: 0,
        }
    }

    #[test]
    fn no_warning_when_below_thresholds() {
        let items = vec![item(ActionKind::CopyAToB, Some(10))];
        let a = assess_plan_risk(&items, 100, RiskThresholds::default());
        assert!(!a.requires_confirmation());
        assert_eq!(a.change_count, 1);
    }

    #[test]
    fn warns_on_mass_delete_count() {
        let items: Vec<PlanItem> = (0..101)
            .map(|_| item(ActionKind::DeleteFromB, None))
            .collect();
        let a = assess_plan_risk(&items, 10_000, RiskThresholds::default());
        assert_eq!(a.delete_count, 101);
        assert!(a.warnings.iter().any(|w| w.code == "delete_count"));
    }

    #[test]
    fn warns_on_delete_ratio() {
        // 6 xóa trên tổng 100 mục = 6% > 5%.
        let items: Vec<PlanItem> = (0..6)
            .map(|_| item(ActionKind::DeleteFromA, None))
            .collect();
        let a = assess_plan_risk(&items, 100, RiskThresholds::default());
        assert!(a.warnings.iter().any(|w| w.code == "delete_ratio"));
    }

    #[test]
    fn warns_on_overwrite_bytes() {
        let big = 2 * 1024 * 1024 * 1024i64; // 2 GB > 1 GB
        let items = vec![item(ActionKind::ReplaceAToB, Some(big))];
        let a = assess_plan_risk(&items, 100, RiskThresholds::default());
        assert_eq!(a.overwrite_bytes, big as u64);
        assert!(a.warnings.iter().any(|w| w.code == "overwrite_bytes"));
    }

    #[test]
    fn warns_on_change_ratio() {
        // 60 thay đổi trên 100 mục = 60% > 50%.
        let items: Vec<PlanItem> = (0..60)
            .map(|_| item(ActionKind::CopyAToB, Some(1)))
            .collect();
        let a = assess_plan_risk(&items, 100, RiskThresholds::default());
        assert!(a.warnings.iter().any(|w| w.code == "change_ratio"));
    }

    #[test]
    fn skip_actions_not_counted_as_change() {
        let items = vec![
            item(ActionKind::Skip, None),
            item(ActionKind::Conflict, None),
        ];
        let a = assess_plan_risk(&items, 100, RiskThresholds::default());
        assert_eq!(a.change_count, 0);
        assert!(!a.requires_confirmation());
    }
}

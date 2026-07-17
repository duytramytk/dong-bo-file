//! Scheduler nội bộ cho tự động đồng bộ theo chu kỳ (GĐ9 Automation).
//!
//! Chỉ chứa logic thời gian thuần (không I/O) để dễ kiểm thử. Việc bền hóa nằm ở
//! `database::schedule_repository`, còn vòng lặp tick nằm ở tầng ứng dụng.
//! Scheduler chỉ tính "đến hạn hay chưa"; việc thực thi sync do tầng trên quyết
//! định để tôn trọng chính sách an toàn (09-Windows §12: không silent sync có xóa).

pub mod repository;

/// Cấu hình lịch của một profile.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Schedule {
    pub profile_id: String,
    pub enabled: bool,
    /// Chu kỳ chạy (phút). Tối thiểu 1.
    pub interval_minutes: i64,
    pub run_on_startup: bool,
    /// Mốc chạy gần nhất (epoch ms). None nếu chưa từng chạy.
    pub last_run_at: Option<i64>,
}

const MS_PER_MINUTE: i64 = 60_000;

/// Lịch đã đến hạn chạy tại thời điểm `now_ms` chưa.
pub fn is_due(s: &Schedule, now_ms: i64) -> bool {
    if !s.enabled {
        return false;
    }
    let interval = s.interval_minutes.max(1) * MS_PER_MINUTE;
    match s.last_run_at {
        None => true,
        Some(last) => now_ms.saturating_sub(last) >= interval,
    }
}

/// Mốc thời gian dự kiến chạy kế tiếp (epoch ms). None nếu tắt.
pub fn next_run_at(s: &Schedule) -> Option<i64> {
    if !s.enabled {
        return None;
    }
    let interval = s.interval_minutes.max(1) * MS_PER_MINUTE;
    Some(s.last_run_at.map(|l| l + interval).unwrap_or(0))
}

/// Lọc các profile_id đến hạn từ danh sách lịch.
pub fn due_profile_ids(list: &[Schedule], now_ms: i64) -> Vec<String> {
    list.iter()
        .filter(|s| is_due(s, now_ms))
        .map(|s| s.profile_id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sched(enabled: bool, interval: i64, last: Option<i64>) -> Schedule {
        Schedule {
            profile_id: "p1".into(),
            enabled,
            interval_minutes: interval,
            run_on_startup: false,
            last_run_at: last,
        }
    }

    #[test]
    fn disabled_never_due() {
        assert!(!is_due(&sched(false, 10, None), 999_999_999));
    }

    #[test]
    fn never_run_is_due_immediately() {
        assert!(is_due(&sched(true, 60, None), 0));
    }

    #[test]
    fn due_after_interval_elapsed() {
        let last = 1_000_000i64;
        let s = sched(true, 10, Some(last));
        assert!(!is_due(&s, last + 9 * MS_PER_MINUTE), "chưa đủ 10 phút");
        assert!(
            is_due(&s, last + 10 * MS_PER_MINUTE),
            "đủ 10 phút thì đến hạn"
        );
    }

    #[test]
    fn interval_floor_is_one_minute() {
        let last = 0i64;
        let s = sched(true, 0, Some(last));
        assert!(!is_due(&s, 30_000));
        assert!(is_due(&s, MS_PER_MINUTE));
    }

    #[test]
    fn next_run_at_computed() {
        assert_eq!(next_run_at(&sched(false, 10, Some(5))), None);
        assert_eq!(next_run_at(&sched(true, 10, None)), Some(0));
        assert_eq!(
            next_run_at(&sched(true, 10, Some(1000))),
            Some(1000 + 10 * MS_PER_MINUTE)
        );
    }

    #[test]
    fn due_profile_ids_filters() {
        let list = vec![
            Schedule {
                profile_id: "a".into(),
                enabled: true,
                interval_minutes: 10,
                run_on_startup: false,
                last_run_at: None,
            },
            Schedule {
                profile_id: "b".into(),
                enabled: false,
                interval_minutes: 10,
                run_on_startup: false,
                last_run_at: None,
            },
            Schedule {
                profile_id: "c".into(),
                enabled: true,
                interval_minutes: 10,
                run_on_startup: false,
                last_run_at: Some(0),
            },
        ];
        let due = due_profile_ids(&list, 5 * MS_PER_MINUTE);
        assert_eq!(due, vec!["a".to_string()]);
    }
}

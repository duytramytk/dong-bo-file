//! Logic quyết định đồng bộ hai chiều dựa trên snapshot baseline (06-Sync §8).
//!
//! Tách riêng thành hàm thuần (không I/O, không hash) để kiểm thử toàn diện các
//! trường hợp. Bên gọi (planner) chịu trách nhiệm tính trạng thái thay đổi của
//! mỗi phía so với baseline (`SideChange`) và so sánh nội dung hiện tại giữa hai
//! phía (`contents_equal`). Ưu tiên an toàn dữ liệu: mọi tình huống nhập nhằng
//! (cả hai đổi khác nhau, một bên xóa một bên sửa) đều trả `Conflict` thay vì tự
//! ý ghi đè/xóa.

/// Trạng thái của một phía tại thời điểm quét, đối chiếu với snapshot baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SideChange {
    /// Có mặt hiện tại, có trong baseline, nội dung không đổi.
    Unchanged,
    /// Có mặt hiện tại, có trong baseline, nội dung khác baseline.
    Changed,
    /// Có mặt hiện tại, không có trong baseline (file mới).
    Created,
    /// Vắng mặt hiện tại, có trong baseline (đã bị xóa kể từ lần sync trước).
    Deleted,
    /// Vắng mặt hiện tại và không có trong baseline (chưa từng tồn tại).
    NotPresent,
}

impl SideChange {
    fn present(self) -> bool {
        matches!(
            self,
            SideChange::Unchanged | SideChange::Changed | SideChange::Created
        )
    }
    /// Có thay đổi thực sự về nội dung so với baseline (mới hoặc sửa).
    fn modified(self) -> bool {
        matches!(self, SideChange::Changed | SideChange::Created)
    }
}

/// Kết quả quyết định cho một comparison_key ở chế độ hai chiều.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TwoWayAction {
    Skip(&'static str),
    ReplaceAToB(&'static str),
    ReplaceBToA(&'static str),
    CopyAToB(&'static str),
    CopyBToA(&'static str),
    DeleteFromA(&'static str),
    DeleteFromB(&'static str),
    Conflict(&'static str),
}

/// Quyết định hành động hai chiều theo bảng quy tắc 06-Sync §8.
///
/// `contents_equal` chỉ có ý nghĩa khi cả hai phía đang có mặt; với các trường
/// hợp một phía vắng mặt, giá trị này bị bỏ qua.
pub fn decide_two_way(a: SideChange, b: SideChange, contents_equal: bool) -> TwoWayAction {
    match (a.present(), b.present()) {
        // Cả hai phía đều có mặt.
        (true, true) => decide_both_present(a, b, contents_equal),

        // Chỉ A có mặt, B vắng.
        (true, false) => match b {
            // B từng tồn tại và đã bị xóa.
            SideChange::Deleted => {
                if a == SideChange::Unchanged {
                    // A không đổi → lan truyền việc xóa sang A.
                    TwoWayAction::DeleteFromA("two_way_b_deleted")
                } else {
                    // A đã bị sửa/mới trong khi B bị xóa → nhập nhằng, giữ lại.
                    TwoWayAction::Conflict("conflict_delete_edit")
                }
            }
            // B chưa từng tồn tại → A là file mới, chép sang B.
            _ => TwoWayAction::CopyAToB("two_way_only_a"),
        },

        // Chỉ B có mặt, A vắng (đối xứng).
        (false, true) => match a {
            SideChange::Deleted => {
                if b == SideChange::Unchanged {
                    TwoWayAction::DeleteFromB("two_way_a_deleted")
                } else {
                    TwoWayAction::Conflict("conflict_delete_edit")
                }
            }
            _ => TwoWayAction::CopyBToA("two_way_only_b"),
        },

        // Cả hai vắng mặt → không còn gì để làm.
        (false, false) => TwoWayAction::Skip("two_way_both_absent"),
    }
}

fn decide_both_present(a: SideChange, b: SideChange, contents_equal: bool) -> TwoWayAction {
    let a_mod = a.modified();
    let b_mod = b.modified();
    match (a_mod, b_mod) {
        // Không bên nào đổi → giữ nguyên.
        (false, false) => TwoWayAction::Skip("two_way_no_change"),
        // Chỉ A đổi → lan truyền A→B.
        (true, false) => TwoWayAction::ReplaceAToB("two_way_a_changed"),
        // Chỉ B đổi → lan truyền B→A.
        (false, true) => TwoWayAction::ReplaceBToA("two_way_b_changed"),
        // Cả hai đổi: nếu đã hội tụ cùng nội dung thì bỏ qua, ngược lại xung đột.
        (true, true) => {
            if contents_equal {
                TwoWayAction::Skip("two_way_converged")
            } else if a == SideChange::Created && b == SideChange::Created {
                TwoWayAction::Conflict("conflict_both_new")
            } else {
                TwoWayAction::Conflict("conflict_both_changed")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SideChange::*;
    use super::*;

    #[test]
    fn no_change_skips() {
        assert_eq!(
            decide_two_way(Unchanged, Unchanged, true),
            TwoWayAction::Skip("two_way_no_change")
        );
    }

    #[test]
    fn a_changed_propagates_to_b() {
        assert_eq!(
            decide_two_way(Changed, Unchanged, false),
            TwoWayAction::ReplaceAToB("two_way_a_changed")
        );
    }

    #[test]
    fn b_changed_propagates_to_a() {
        assert_eq!(
            decide_two_way(Unchanged, Changed, false),
            TwoWayAction::ReplaceBToA("two_way_b_changed")
        );
    }

    #[test]
    fn both_changed_differing_is_conflict() {
        assert_eq!(
            decide_two_way(Changed, Changed, false),
            TwoWayAction::Conflict("conflict_both_changed")
        );
    }

    #[test]
    fn both_changed_converged_skips() {
        assert_eq!(
            decide_two_way(Changed, Changed, true),
            TwoWayAction::Skip("two_way_converged")
        );
    }

    #[test]
    fn both_new_differing_is_conflict() {
        assert_eq!(
            decide_two_way(Created, Created, false),
            TwoWayAction::Conflict("conflict_both_new")
        );
    }

    #[test]
    fn both_new_identical_skips() {
        assert_eq!(
            decide_two_way(Created, Created, true),
            TwoWayAction::Skip("two_way_converged")
        );
    }

    #[test]
    fn b_deleted_and_a_unchanged_deletes_a() {
        // A1 == A0, B1 missing → A xóa theo (lan truyền xóa).
        assert_eq!(
            decide_two_way(Unchanged, Deleted, false),
            TwoWayAction::DeleteFromA("two_way_b_deleted")
        );
    }

    #[test]
    fn a_deleted_and_b_unchanged_deletes_b() {
        assert_eq!(
            decide_two_way(Deleted, Unchanged, false),
            TwoWayAction::DeleteFromB("two_way_a_deleted")
        );
    }

    #[test]
    fn delete_vs_edit_is_conflict() {
        // A1 missing, B1 != B0 → conflict xóa/sửa.
        assert_eq!(
            decide_two_way(Deleted, Changed, false),
            TwoWayAction::Conflict("conflict_delete_edit")
        );
        assert_eq!(
            decide_two_way(Changed, Deleted, false),
            TwoWayAction::Conflict("conflict_delete_edit")
        );
    }

    #[test]
    fn only_a_new_copies_to_b() {
        assert_eq!(
            decide_two_way(Created, NotPresent, false),
            TwoWayAction::CopyAToB("two_way_only_a")
        );
    }

    #[test]
    fn only_b_new_copies_to_a() {
        assert_eq!(
            decide_two_way(NotPresent, Created, false),
            TwoWayAction::CopyBToA("two_way_only_b")
        );
    }

    #[test]
    fn both_deleted_skips() {
        assert_eq!(
            decide_two_way(Deleted, Deleted, false),
            TwoWayAction::Skip("two_way_both_absent")
        );
    }

    #[test]
    fn new_a_over_unchanged_b_propagates_a() {
        // A mới/đổi trong khi B không đổi so với baseline → xem A là bên thay đổi.
        assert_eq!(
            decide_two_way(Created, Unchanged, false),
            TwoWayAction::ReplaceAToB("two_way_a_changed")
        );
    }
}

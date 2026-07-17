# 11 — Testing and QA Plan

## 1. Mục tiêu kiểm thử

- Kế hoạch đồng bộ đúng.
- Không xóa hoặc ghi đè ngoài kế hoạch.
- Recovery đúng sau crash.
- UI phản hồi với dữ liệu lớn.
- Hoạt động trên nhiều filesystem và loại ổ.
- Lỗi được báo rõ.

## 2. Unit test

### Path

- Relative path.
- Nested folder.
- Case folding.
- Unicode.
- Reserved names.
- Long path.
- Separator.
- `..`.
- Empty path.

### Compare

- Same size, same time.
- Same size, different time.
- Different size.
- Same hash.
- Different hash.
- Missing one side.
- Type mismatch.
- Timestamp tolerance.

### Plan

- Update A → B.
- Copy missing.
- Mirror.
- Two-way matrix.
- Conflict.
- Delete policy.
- Exclude rules.

### Safety

- Temp naming.
- Backup naming.
- Collision avoidance.
- Journal transitions.
- Retry classification.
- Disk space calculation.

## 3. Integration test

Dùng thư mục tạm:

1. Tạo cây A và B.
2. Chạy scan.
3. Kiểm tra plan.
4. Chạy sync.
5. So cây thư mục.
6. Kiểm tra database.
7. Kiểm tra không còn temp ngoài dự kiến.

## 4. Matrix test two-way

Cần bảng trạng thái:

| Snapshot | A hiện tại | B hiện tại | Kết quả |
|---|---|---|---|
| Có | Không đổi | Không đổi | Skip |
| Có | Sửa | Không đổi | A → B |
| Có | Không đổi | Sửa | B → A |
| Có | Sửa | Sửa | Conflict |
| Có | Xóa | Không đổi | Delete B hoặc policy |
| Có | Xóa | Sửa | Conflict |
| Không có | Mới | Mới khác | Conflict |
| Không có | Mới | Mới giống hash | Treat same |

## 5. Fault injection

Chèn lỗi giả lập tại:

- Open source.
- Read source.
- Create temp.
- Write temp.
- Flush.
- Verify.
- Backup rename.
- Commit rename.
- DB update.
- Snapshot update.
- Cleanup.

Mỗi điểm cần test restart và recovery.

## 6. Test cancellation

- Cancel khi scan.
- Cancel khi hash.
- Cancel giữa file nhỏ.
- Cancel giữa file lớn.
- Cancel trước rename.
- Cancel sau rename.
- Cancel khi retry.
- Cancel khi ổ bị rút.

## 7. Test ổ đĩa

- NTFS SSD.
- NTFS HDD.
- exFAT USB.
- FAT32 USB.
- Network share nếu hỗ trợ.
- Ổ gần đầy.
- Ổ read-only.
- Ổ bị rút.
- Drive letter đổi.

## 8. Test file

- 0 byte.
- 1 byte.
- 1 MB.
- 1 GB.
- >4 GB trên filesystem phù hợp.
- Unicode name.
- Emoji.
- Hidden.
- Read-only.
- Locked.
- Sparse.
- Symlink.
- Junction.
- Case collision.
- Tên rất dài.

## 9. Performance test

### Dataset

- 10.000 file nhỏ.
- 100.000 file nhỏ.
- 1.000 file lớn.
- Cây thư mục sâu.
- Nhiều file bị exclude.
- HDD và SSD.

### Chỉ số

- Scan time.
- Compare time.
- Hash throughput.
- Copy throughput.
- Peak RAM.
- CPU.
- UI frame responsiveness.
- DB size.
- Event count.

## 10. UI test

- Wizard.
- Preview filter.
- Selection.
- Huge list virtualization.
- Progress.
- Cancel dialog.
- Error details.
- History.
- Recovery.
- Keyboard navigation.
- Dark mode.
- Scaling 125%, 150%, 200%.

## 11. Security test

- IPC command validation.
- Path traversal.
- Symlink escape.
- Malicious filename.
- Invalid JSON.
- Huge payload.
- Unauthorized shell command.
- Database injection.
- Log injection.
- Tampered update.

## 12. Regression suite

Mỗi bug mất dữ liệu phải có test regression bắt buộc.

Bộ regression tối thiểu chạy trên CI:

- 50–100 unit test path/compare.
- 20–30 integration scenario.
- 10 recovery scenario.
- 5 cancellation scenario.
- 5 permission scenario.

## 13. Manual release checklist

- Cài sạch.
- Upgrade từ bản trước.
- Uninstall.
- Sync Documents → USB.
- Rút USB giữa copy.
- Hết dung lượng giả lập.
- Crash injection.
- Recovery.
- Export logs.
- Kiểm tra installer signature.

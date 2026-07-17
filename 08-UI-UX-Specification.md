# 08 — UI/UX Specification

## 1. Nguyên tắc thiết kế

- Người dùng luôn biết ứng dụng sắp làm gì.
- Không giấu thao tác xóa hoặc ghi đè.
- Không bắt người dùng hiểu thuật ngữ kỹ thuật.
- Mỗi lỗi cần chỉ ra file và cách xử lý.
- Danh sách lớn vẫn mượt.
- Hành động chính rõ ràng nhưng không thúc ép người dùng bỏ qua preview.

## 2. Bố cục ứng dụng

### Sidebar

- Tổng quan.
- Hồ sơ đồng bộ.
- Lịch sử.
- Khôi phục.
- Cài đặt.
- Trợ giúp.

### Header

- Tên màn hình.
- Trạng thái job hiện tại.
- Nút mở log.
- Theme.
- Menu.

## 3. Màn hình Tổng quan

Hiển thị:

- Số profile.
- Profile cần chú ý.
- Lần chạy gần nhất.
- Tổng dữ liệu đã đồng bộ.
- Session lỗi gần đây.
- Ổ ngoài đang kết nối.
- Nút tạo profile.

Thẻ profile gồm:

- Tên.
- A và B.
- Mode.
- Last run.
- Trạng thái.
- Nút Quét.
- Nút Chạy.
- Menu sửa/xóa.

## 4. Wizard tạo profile

### Bước 1 — Chọn thư mục

Hai ô A và B, nút Browse, Swap, Open.

Hiển thị:

- Volume.
- Dung lượng trống.
- Quyền đọc/ghi.
- Cảnh báo nested path.

### Bước 2 — Chọn chế độ

Card:

- Chỉ cập nhật A → B.
- Copy missing only.
- Mirror.
- Two-way.
- Verify only.

Mỗi card có mô tả và mức rủi ro.

### Bước 3 — Quy tắc

- Exclude patterns.
- Follow symlink.
- Hidden files.
- Hash policy.
- Conflict policy.
- Delete policy.

### Bước 4 — Xác nhận

Tóm tắt và nút **Lưu & Quét lần đầu**.

## 5. Màn hình Preview

### Header summary

- File mới.
- File cập nhật.
- File xóa.
- Conflict.
- Error.
- Tổng bytes.
- Dung lượng trống.

### Bộ lọc

- Action type.
- Risk.
- Extension.
- Search path.
- Selected only.
- Errors only.

### Bảng

Cột:

- Checkbox.
- Hành động.
- Đường dẫn.
- Nguồn.
- Đích.
- Kích thước.
- Thời gian sửa.
- Lý do.
- Risk.
- Menu.

Bảng phải virtualized.

### Màu trạng thái

- Copy: trung tính hoặc xanh.
- Replace: vàng/cam.
- Delete: đỏ.
- Conflict: tím hoặc đỏ đậm.
- Skip: xám.
- Error: đỏ.

Không chỉ dựa vào màu; phải có icon và text.

## 6. Panel chi tiết file

Khi chọn một dòng:

- Đường dẫn đầy đủ A.
- Đường dẫn đầy đủ B.
- Size hai bên.
- Modified time hai bên.
- Hash nếu có.
- Snapshot cũ.
- Lý do chọn action.
- Nút mở thư mục.
- Nút bỏ qua.
- Nút đổi policy cho file.

## 7. Màn hình Running

Hiển thị:

- Phase.
- Progress tổng.
- File hiện tại.
- Files processed.
- Bytes processed.
- Speed.
- ETA.
- Errors.
- Pause.
- Cancel.

Không cập nhật UI với tần suất quá cao.

## 8. Màn hình Result

- Thành công/không hoàn tất.
- Tổng file.
- Thành công.
- Thất bại.
- Bỏ qua.
- Dung lượng.
- Thời gian.
- Danh sách lỗi.
- Retry failed.
- Export report.
- Rollback nếu hỗ trợ.

## 9. Màn hình History

Bảng:

- Thời gian.
- Profile.
- Mode.
- Status.
- File count.
- Bytes.
- Duration.
- Errors.

Có bộ lọc ngày, profile và trạng thái.

## 10. Màn hình Recovery

Hiển thị session bị gián đoạn:

- Profile.
- Thời điểm.
- Phase.
- Ổ đích.
- Số action đã commit.
- Số action đang dang dở.
- Resume.
- Rollback.
- Cleanup.
- View journal.

## 11. Cài đặt

- Ngôn ngữ.
- Theme.
- Start with Windows.
- Minimize to tray.
- Default hash policy.
- Concurrency.
- Buffer size nâng cao.
- History retention.
- Backup retention.
- Notification.
- Diagnostics.

Ẩn setting kỹ thuật sau mục Advanced.

## 12. Copywriting

Không dùng:

- “Operation failed.”
- “Unknown error.”
- “Sync broken.”

Nên dùng:

- “Không thể đọc `report.docx` vì file đang được Microsoft Word sử dụng.”
- “Ổ đích chỉ còn 320 MB, trong khi phiên này cần khoảng 1,2 GB.”
- “Kế hoạch đã cũ vì file nguồn thay đổi sau khi quét. Hãy quét lại.”

## 13. Accessibility

- Tab order hợp lý.
- Focus visible.
- Icon có label.
- Dialog trap focus.
- Table có row semantics.
- Shortcut:
  - Ctrl+N: profile mới.
  - Ctrl+R: quét lại.
  - Ctrl+Enter: chạy plan.
  - Esc: đóng dialog.
- Contrast đạt mức tốt.

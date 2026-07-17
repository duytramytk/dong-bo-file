# 02 — User Flows and Sync Modes

## 1. Luồng tạo profile

1. Người dùng bấm **Tạo hồ sơ mới**.
2. Nhập tên profile.
3. Chọn thư mục A.
4. Chọn thư mục B.
5. Hệ thống kiểm tra:
   - Hai thư mục có tồn tại không.
   - Có nằm lồng trong nhau không.
   - Có trùng nhau không.
   - Có đủ quyền đọc/ghi không.
   - Có phải cùng một volume hay không.
6. Chọn chế độ đồng bộ.
7. Chọn quy tắc loại trừ.
8. Chọn chính sách ghi đè, xóa và hash.
9. Lưu profile.
10. Bấm **Quét và xem trước**.

## 2. Luồng quét

1. Backend tạo `scan_session`.
2. Quét A và B song song với concurrency giới hạn.
3. Chuẩn hóa đường dẫn tương đối.
4. Áp dụng exclude rules.
5. Ghép cặp file theo đường dẫn tương đối.
6. So sánh metadata.
7. Tính hash cho file cần xác minh.
8. Tạo `sync_plan`.
9. Gửi summary về UI.
10. UI tải từng trang của plan để tránh payload lớn.

## 3. Luồng chạy đồng bộ

1. Người dùng xem plan.
2. Người dùng bỏ chọn file nếu cần.
3. Backend xác minh plan chưa bị stale.
4. Kiểm tra dung lượng trống.
5. Khóa profile để tránh chạy trùng.
6. Tạo `sync_session`.
7. Thực hiện từng action.
8. Gửi tiến trình theo batch.
9. Ghi log action.
10. Cập nhật snapshot.
11. Hoàn tất hoặc chuyển trạng thái lỗi.
12. Hiển thị báo cáo.

## 4. Các chế độ đồng bộ

### 4.1. Update A → B

Chỉ sao chép file mới hoặc file mới hơn từ A sang B.

Quy tắc:

- Chỉ có ở A: copy A → B.
- Chỉ có ở B: giữ nguyên.
- A mới hơn: copy A → B.
- B mới hơn: cảnh báo hoặc giữ nguyên.
- Giống nhau: bỏ qua.
- Không xóa.

Đây là chế độ mặc định cho MVP.

### 4.2. Mirror A → B

Mục tiêu là B giống A.

Quy tắc:

- Chỉ có ở A: copy A → B.
- Chỉ có ở B: delete ở B.
- A khác B: ghi đè B bằng A.
- File lỗi: không tiếp tục xóa dây chuyền nếu rủi ro cao.

Phải có preview và xác nhận đặc biệt vì có thao tác xóa.

### 4.3. Two-way Sync

Đồng bộ thay đổi ở cả A và B.

Không thể chỉ dựa vào thời gian sửa hiện tại. Cần snapshot của lần đồng bộ thành công gần nhất.

Phân loại:

- Chỉ A thay đổi: copy A → B.
- Chỉ B thay đổi: copy B → A.
- Cả hai cùng thay đổi: conflict.
- Một bên xóa, bên kia không đổi: truyền thao tác xóa theo policy.
- Một bên xóa, bên kia sửa: conflict.
- File mới ở cả hai cùng tên: conflict nếu hash khác.

### 4.4. Copy Missing Only

Chỉ sao chép file chưa tồn tại ở đích.

Không ghi đè và không xóa. Phù hợp để gom dữ liệu nhưng có thể tạo hai phiên bản khác nhau mà ứng dụng không tự cập nhật.

### 4.5. Verify Only

Chỉ quét và báo khác biệt.

Không thay đổi dữ liệu. Phù hợp để kiểm tra bản sao sau khi copy bằng công cụ khác.

## 5. Chính sách xung đột

### 5.1. Ask Every Time

Dừng hoặc gom toàn bộ conflict để người dùng chọn.

### 5.2. Prefer A

Luôn dùng bản A. Chỉ cho phép trong profile đã cấu hình rõ.

### 5.3. Prefer B

Luôn dùng bản B.

### 5.4. Keep Both

Giữ cả hai bằng cách đổi tên:

```text
report.docx
report.conflict-B.2026-07-10T08-30-00.docx
```

Tên mới phải tránh ký tự không hợp lệ và collision.

### 5.5. Newer Wins

Không nên là mặc định vì timestamp có thể sai. Chỉ dùng khi người dùng chấp nhận rủi ro.

## 6. Quy tắc loại trừ

Hỗ trợ cú pháp gần `.gitignore`:

```text
*.tmp
*.log
node_modules/
target/
.git/
**/.DS_Store
Thumbs.db
desktop.ini
```

Cần hỗ trợ:

- Glob.
- Thư mục.
- Negation nếu thư viện cho phép.
- Case sensitivity theo filesystem.
- Preview rule.
- Rule theo profile.
- Rule hệ thống mặc định.

## 7. Luồng hủy

Khi người dùng bấm Hủy:

1. Frontend gửi `cancel_session`.
2. Backend đặt cancellation token.
3. Action hiện tại hoàn tất đến safe point.
4. Không bắt đầu action mới.
5. File tạm chưa hoàn tất bị xóa hoặc ghi vào recovery list.
6. Session chuyển `cancelled`.
7. UI hiển thị phần đã hoàn thành và phần chưa chạy.

Không nên kill thread hoặc process đột ngột.

## 8. Luồng recovery sau crash

Khi mở ứng dụng:

1. Tìm session có trạng thái `running`.
2. Chuyển thành `interrupted`.
3. Kiểm tra journal.
4. Liệt kê file tạm.
5. Xác định action đã commit hay chưa.
6. Cho người dùng:
   - Tiếp tục.
   - Rollback.
   - Chỉ dọn file tạm.
   - Đánh dấu bỏ qua.

## 9. Cảnh báo UX bắt buộc

Cần cảnh báo riêng khi:

- Hai thư mục nằm lồng nhau.
- Một thư mục là root ổ đĩa.
- Đích là USB gần đầy.
- Mirror sẽ xóa nhiều file.
- Số file xóa vượt ngưỡng.
- Tổng dung lượng ghi đè lớn.
- Profile chưa từng chạy nhưng đang dùng two-way.
- Clock skew nghiêm trọng.
- Nhiều file lỗi quyền truy cập.

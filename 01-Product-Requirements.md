# 01 — Product Requirements

## 1. Tên tạm thời

**FolderSync Desktop**

Tên có thể đổi ở giai đoạn branding. Trong code nên dùng tên nội bộ trung tính như `folder_sync`.

## 2. Vấn đề cần giải quyết

Người dùng thường có dữ liệu ở nhiều nơi:

- Thư mục làm việc trên ổ C.
- Thư mục dự phòng trên ổ D.
- USB.
- Ổ cứng ngoài.
- Thư mục chia sẻ nội bộ.
- Thư mục dự án cần sao lưu định kỳ.

Việc sao chép thủ công dễ gây ra:

- Bỏ sót file.
- Ghi đè nhầm file mới.
- Xóa nhầm dữ liệu.
- Không biết file nào đã thay đổi.
- Không có lịch sử để kiểm tra.
- Không thể khôi phục khi quá trình bị gián đoạn.

## 3. Đối tượng người dùng

### 3.1. Người dùng phổ thông

Muốn sao lưu Documents, Pictures hoặc thư mục công việc sang ổ ngoài.

### 3.2. Nhân viên văn phòng

Muốn đồng bộ thư mục dự án giữa máy tính và USB mà không cần dùng cloud.

### 3.3. Lập trình viên

Muốn mirror mã nguồn hoặc build artifacts, có quy tắc bỏ qua `.git`, `node_modules`, `target`.

### 3.4. Người quản trị dữ liệu nhỏ

Muốn chạy nhiều profile đồng bộ và xem lịch sử lỗi.

## 4. Mục tiêu sản phẩm

- Người mới có thể tạo profile đồng bộ trong dưới 2 phút.
- Người dùng luôn nhìn thấy kế hoạch trước khi đồng bộ.
- Không mất dữ liệu do ứng dụng tự ý ghi đè hoặc xóa.
- Quét 100.000 file mà giao diện vẫn phản hồi.
- Có thể xác định file nào lỗi và lý do lỗi.
- Có thể chạy lại các file lỗi mà không cần chạy lại toàn bộ.
- Có thể tiếp tục sau khi ứng dụng bị đóng bất ngờ.

## 5. Chức năng bắt buộc

### 5.1. Quản lý profile

Mỗi profile có:

- Tên.
- Thư mục A.
- Thư mục B.
- Chế độ đồng bộ.
- Quy tắc loại trừ.
- Chính sách xung đột.
- Chính sách xóa.
- Chính sách xác minh.
- Trạng thái kích hoạt.
- Thời gian chạy gần nhất.

### 5.2. Quét và so sánh

Hệ thống phải:

- Duyệt cây thư mục.
- Tạo đường dẫn tương đối chuẩn hóa.
- So sánh theo tên, kích thước, thời gian sửa và hash khi cần.
- Phân loại hành động.
- Báo file không đọc được.
- Bỏ qua file theo rule.
- Không đi theo symlink mặc định.

### 5.3. Xem trước

Trước khi chạy, UI phải hiển thị:

- File sẽ sao chép A → B.
- File sẽ sao chép B → A.
- File sẽ ghi đè.
- File sẽ xóa.
- File xung đột.
- File bị bỏ qua.
- File lỗi.
- Tổng dung lượng cần sao chép.
- Dung lượng trống ở đích.

### 5.4. Thực hiện đồng bộ

Hệ thống phải:

- Tạo transaction logic cho phiên.
- Ghi nhật ký hành động.
- Sao chép qua file tạm.
- Flush dữ liệu nếu cần.
- Xác minh sau sao chép theo chính sách.
- Đổi tên atomically khi hệ thống hỗ trợ.
- Cập nhật snapshot.
- Cho phép hủy an toàn.

### 5.5. Lịch sử

Mỗi phiên lưu:

- Profile.
- Thời gian bắt đầu và kết thúc.
- Trạng thái.
- Số file thành công.
- Số file thất bại.
- Tổng bytes.
- Chi tiết hành động.
- Lý do lỗi.

## 6. Chức năng sau MVP

- Đồng bộ hai chiều.
- Xử lý xung đột theo snapshot.
- Mirror có xóa.
- Rollback.
- Lịch chạy.
- Tự động chạy khi cắm USB.
- Theo dõi thư mục thời gian thực.
- System tray.
- Notification.
- Mã hóa profile chứa thông tin nhạy cảm.
- Đồng bộ qua mạng LAN.
- Hỗ trợ NAS.
- Hỗ trợ SFTP hoặc cloud adapter.

## 7. Yêu cầu phi chức năng

### 7.1. Hiệu năng

- Không load toàn bộ nội dung file vào RAM.
- Dùng buffer khi copy và hash.
- Hạn chế hash toàn bộ.
- Có giới hạn concurrency.
- UI không bị block khi scan hoặc sync.
- Hỗ trợ danh sách lớn bằng virtualized table.

### 7.2. Độ tin cậy

- Không mất dữ liệu khi crash.
- Phiên đang chạy có trạng thái `interrupted`.
- Có thể dọn file tạm của phiên lỗi.
- Mọi thao tác phải idempotent ở mức hợp lý.

### 7.3. Khả dụng

- Có dark mode.
- Hỗ trợ tiếng Việt trước, tiếng Anh sau.
- Thông báo lỗi phải dễ hiểu.
- Các hành động nguy hiểm có màu và cảnh báo rõ.
- Bàn phím và screen reader hoạt động ở mức cơ bản.

### 7.4. Bảo mật

- Không upload dữ liệu.
- Không gửi tên file ra ngoài.
- Log không ghi nội dung file.
- Hạn chế quyền Tauri theo capability.
- Không cho frontend truy cập filesystem tùy ý.

## 8. Các giới hạn cần công bố

- Không đồng bộ file đang bị khóa độc quyền.
- Không đảm bảo bảo toàn toàn bộ ACL trong MVP.
- Không tự giải quyết xung đột nội dung.
- Không hỗ trợ filesystem có hành vi thời gian sửa không ổn định mà không bật hash.
- Không coi đồng bộ thư mục là thay thế cho backup phiên bản đầy đủ.
- Không theo symlink mặc định.
- Không hỗ trợ remote cloud trong phiên bản desktop đầu tiên.

## 9. Tiêu chí thành công MVP

MVP được coi là thành công khi:

- Tạo profile và quét được hai thư mục.
- Kế hoạch đúng với bộ test chuẩn.
- Sao chép 10.000 file không crash.
- Hủy giữa chừng không làm hỏng file đích.
- Mất kết nối ổ ngoài được báo rõ.
- Lịch sử phiên được ghi đầy đủ.
- Không xóa file ngoài kế hoạch.

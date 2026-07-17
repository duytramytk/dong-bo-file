# 07 — Safety, Rollback and Recovery

## 1. Mục tiêu an toàn

Ứng dụng phải ưu tiên không làm mất dữ liệu, ngay cả khi:

- Mất điện.
- Ứng dụng crash.
- Ổ USB bị rút.
- Hết dung lượng.
- File nguồn thay đổi giữa lúc copy.
- Antivirus khóa file.
- Người dùng bấm hủy.
- Database bị lỗi giữa phiên.

## 2. Mô hình commit file

Đối với replace:

```text
1. Validate source and destination
2. Create journal row
3. Copy source to temp
4. Flush temp
5. Verify temp
6. Move old destination to backup
7. Rename temp to destination
8. Mark committed
9. Update snapshot
10. Cleanup backup by retention
```

Không được xóa file cũ trước khi temp hoàn tất và được xác minh.

## 3. Thư mục nội bộ

Có thể dùng:

```text
.destination-root/
└── .foldersync/
    ├── temp/
    ├── backup/
    ├── journal/
    └── metadata/
```

Hoặc đặt temp cạnh file đích để hỗ trợ atomic rename. Nếu đặt cạnh file đích, tên phải khó collision và có marker rõ ràng.

## 4. Backup retention

Các policy:

- Giữ đến khi phiên hoàn tất.
- Giữ 24 giờ.
- Giữ N phiên.
- Giữ theo dung lượng tối đa.
- Xóa ngay sau verify — không khuyến nghị cho bản đầu.

## 5. Recovery journal

Trước mỗi bước nguy hiểm phải ghi phase.

Ví dụ:

```text
prepared
temp_created
copy_finished
verified
backup_moved
destination_committed
snapshot_updated
cleanup_finished
```

Khi startup, backend đọc journal chưa commit.

## 6. Quy tắc recovery

### 6.1. Temp tồn tại, destination cũ còn nguyên

Có thể xóa temp hoặc tiếp tục verify rồi commit.

### 6.2. Backup tồn tại, destination chưa có

Phải khôi phục backup trước hoặc hoàn tất rename temp nếu temp đã verify.

### 6.3. Destination mới tồn tại, journal chưa commit

So hash hoặc metadata:

- Nếu đúng với nguồn/plan: đánh dấu commit.
- Nếu không xác định: không tự xóa; yêu cầu người dùng.

### 6.4. Ổ đích bị mất kết nối

Giữ session `interrupted`. Khi volume quay lại, xác minh serial trước khi resume.

## 7. Rollback phiên

Rollback theo thứ tự ngược action:

- File được tạo mới: xóa hoặc đưa vào trash.
- File bị replace: khôi phục backup.
- File bị xóa: khôi phục từ backup.
- Directory tạo mới: xóa nếu rỗng.
- Rename: đổi về tên cũ.

Rollback cũng phải có journal riêng vì rollback có thể bị gián đoạn.

## 8. Giới hạn rollback

Rollback không thể đảm bảo tuyệt đối khi:

- Người dùng sửa file sau khi sync.
- Backup đã bị dọn.
- Ổ ngoài bị hỏng.
- File bị phần mềm khác khóa.
- ACL hoặc metadata đặc biệt không được lưu.
- Người dùng tự xóa thư mục `.foldersync`.

UI cần giải thích rõ phạm vi rollback.

## 9. Disk space check

Trước chạy:

```text
required = bytes_to_copy + temp_overhead + backup_overhead + safety_margin
```

Không chỉ dùng tổng bytes copy, vì replace có thể cần đồng thời temp và backup.

Safety margin đề xuất:

- Tối thiểu 256 MB.
- Hoặc 5% dung lượng cần ghi.
- Lấy giá trị lớn hơn.

## 10. Ngưỡng cảnh báo nguy hiểm

Cảnh báo mạnh khi:

- Xóa > 100 file.
- Xóa > 5% tổng file ở đích.
- Ghi đè > 1 GB.
- Thay đổi > 50% profile.
- Root là volume root.
- Hai bên có thời gian hệ thống lệch lớn.
- Snapshot không tồn tại cho two-way.
- Nhiều case collision.

Các con số nên cấu hình được.

## 11. Không sử dụng recycle bin như bảo đảm duy nhất

Recycle Bin có thể:

- Không hoạt động trên một số volume.
- Có giới hạn dung lượng.
- Bị dọn.
- Hành vi khác trên network share.

Do đó backup nội bộ vẫn hữu ích cho phiên đồng bộ.

## 12. Database backup

- Backup SQLite trước migration.
- Có thể checkpoint WAL khi đóng sạch.
- Không đặt database trong thư mục đang được profile đồng bộ.
- Nếu database hỏng, vẫn không được tự xóa dữ liệu người dùng.
- Cho phép export diagnostics.

## 13. Kiểm thử phục hồi bắt buộc

Phải test crash tại từng phase:

- Sau tạo temp.
- Giữa copy.
- Sau verify.
- Sau move backup.
- Sau rename commit.
- Trước update snapshot.
- Sau update snapshot.
- Giữa rollback.

# 13 — Observability and Error Handling

## 1. Mục tiêu

Khi lỗi xảy ra, người dùng và lập trình viên phải biết:

- Lỗi ở phase nào.
- File nào.
- Mã lỗi.
- Có retry được không.
- Có ảnh hưởng dữ liệu không.
- Có cần recovery không.

## 2. Structured logging

Dùng `tracing`.

Field gợi ý:

```text
timestamp
level
target
job_id
session_id
profile_id
action_id
phase
relative_path
error_code
os_error
duration_ms
bytes
```

Không chỉ log chuỗi tự do.

## 3. Correlation ID

Mỗi scan, plan và sync có ID. Mọi log của phiên phải mang session ID để lọc.

## 4. Error code

Ví dụ:

```text
FS_PATH_INVALID
FS_PATH_NESTED
FS_PERMISSION_DENIED
FS_FILE_LOCKED
FS_DISK_FULL
FS_DEVICE_REMOVED
FS_PLAN_STALE
FS_VERIFY_FAILED
DB_WRITE_FAILED
JOB_CANCELLED
RECOVERY_REQUIRED
```

Code phải ổn định giữa các phiên bản.

## 5. Severity

- Info.
- Warning.
- Recoverable error.
- Fatal session error.
- Recovery required.
- Data risk.

Không phải mọi file lỗi đều làm fail toàn session. Policy có thể cho tiếp tục.

## 6. User-facing error

Mẫu:

```text
Không thể sao chép “Work/report.docx”.
Nguyên nhân: file đang được ứng dụng khác sử dụng.
Bạn có thể đóng file rồi bấm “Thử lại”.
```

Chi tiết kỹ thuật đặt trong expandable panel.

## 7. Session summary

Sau phiên:

- Total.
- Success.
- Failed.
- Skipped.
- Warning.
- Bytes.
- Duration.
- Average speed.
- Recovery pending.
- Retry available.

## 8. Diagnostic bundle

Có thể export ZIP chứa:

- App version.
- OS version.
- Sanitized config.
- Log liên quan session.
- Database schema version.
- Error summary.
- Không chứa file người dùng.
- Redact absolute path nếu chọn.

## 9. Log rotation

- Giới hạn dung lượng.
- Rotate theo ngày hoặc size.
- Giữ N ngày.
- Không xóa log đang cần recovery.
- UI có nút dọn.

## 10. Metrics nội bộ

Không nhất thiết gửi ra ngoài. Có thể dùng để tối ưu:

- Scan entries/sec.
- Hash MB/s.
- Copy MB/s.
- DB batch latency.
- Event rate.
- Retry count.
- Peak queue length.

## 11. Panic handling

- Tránh panic.
- Cài panic hook để ghi log.
- Session đang chạy chuyển `interrupted` khi app mở lại.
- Không hiển thị stack trace thô cho người dùng phổ thông.

## 12. Error mapping

Tách:

- `std::io::Error`.
- OS error code.
- Domain error.
- UI message.

Không để frontend tự đoán lỗi từ text.

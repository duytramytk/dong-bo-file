# 12 — Security and Privacy

## 1. Nguyên tắc

- Local-first.
- Không upload file.
- Không gửi tên file ra ngoài.
- Least privilege.
- Validate mọi input từ frontend.
- Không chạy command shell tùy ý.
- Không ghi nội dung file vào log.

## 2. Threat model

Nguồn rủi ro:

- Frontend bị XSS.
- Plugin Tauri cấp quyền quá rộng.
- Path traversal.
- Symlink dẫn ra ngoài root.
- File name đặc biệt.
- DB bị sửa.
- Update giả.
- Log làm lộ đường dẫn.
- Người dùng chọn nhầm root nhạy cảm.
- Malware can thiệp file trong lúc sync.

## 3. IPC security

Mỗi command phải:

- Validate ID.
- Validate path thuộc profile.
- Không nhận absolute destination tùy ý nếu không cần.
- Không cho frontend truyền raw SQL.
- Không cho frontend truyền shell command.
- Rate-limit command nặng nếu cần.
- Kiểm tra session ownership trong app state.

## 4. Path containment

Trước thao tác:

```text
candidate must be inside canonical root
```

Nhưng canonicalization có thể bị ảnh hưởng bởi symlink. Cần kiểm tra theo policy và tránh TOCTOU càng nhiều càng tốt.

Không tin chuỗi nối path từ frontend.

## 5. Symlink attack

Mặc định không follow symlink.

Trước commit file đích:

- Kiểm tra parent path không bị đổi thành symlink ngoài root.
- Có thể mở handle an toàn hơn ở mức hệ điều hành trong phiên bản nâng cao.
- Nếu phát hiện reparse bất thường, dừng action.

## 6. Database

- Dùng parameterized query.
- Không lưu mật khẩu.
- File DB trong app data directory.
- Hạn chế quyền file nếu có thể.
- Backup trước migration.
- Validate enum từ DB.

## 7. Logging privacy

Mức log:

- Default: relative path.
- Diagnostics opt-in: absolute path.
- Không log nội dung.
- Không log hash nếu không cần.
- Cho phép redact username trong path export.
- Bundle diagnostics phải được người dùng xác nhận.

## 8. Auto update

- Bắt buộc ký update.
- Verify signature.
- HTTPS.
- Không thực thi file update chưa xác minh.
- Không update khi session đang chạy.
- Có rollback version nếu update lỗi.

## 9. Code signing

Bản phát hành Windows nên được ký để:

- Giảm cảnh báo SmartScreen.
- Xác minh publisher.
- Giảm nguy cơ binary bị thay thế.

## 10. Dependency security

- Khóa version.
- Chạy audit Rust và npm.
- Giảm plugin không cần thiết.
- Kiểm tra license.
- Không dùng crate không duy trì cho thao tác an toàn cốt lõi nếu có lựa chọn tốt hơn.

## 11. Dữ liệu người dùng

Ứng dụng lưu:

- Đường dẫn profile.
- Cấu hình.
- Metadata file.
- Hash tùy chọn.
- Lịch sử thao tác.

Ứng dụng không lưu:

- Nội dung file.
- Thông tin cloud.
- Mật khẩu.
- Telemetry mặc định.

## 12. Telemetry

Nếu có telemetry sau này:

- Opt-in.
- Chỉ số tổng hợp.
- Không có path.
- Không có file name.
- Không có hash.
- Có nút tắt.
- Có tài liệu dữ liệu thu thập.

## 13. Chế độ portable

Nếu có portable:

- Cảnh báo database nằm cạnh executable.
- Không lưu dữ liệu nhạy cảm plaintext trên USB dùng chung.
- Không auto-run mà không xác nhận.

# 09 — Windows and Tauri Integration

## 1. Phạm vi Windows

Hỗ trợ:

- Windows 10 64-bit.
- Windows 11 64-bit.
- NTFS là mục tiêu chính.
- FAT32/exFAT cần test riêng.
- Network share có thể để experimental.

## 2. WebView2

Tauri trên Windows dùng WebView2.

Bộ cài cần:

- Kiểm tra WebView2 runtime.
- Dùng bootstrapper hoặc offline installer theo chiến lược phát hành.
- Hiển thị lỗi rõ nếu runtime thiếu.

## 3. Quyền Tauri

Chỉ bật capability cần thiết.

Frontend không nên có quyền filesystem rộng. Nên gọi command Rust như:

- `select_folder`
- `validate_profile_paths`
- `start_scan`

Thay vì cho JavaScript tự đọc mọi file.

## 4. File dialog

Dùng plugin dialog để chọn folder. Sau khi chọn, backend phải validate lại. Không tin đường dẫn từ frontend.

## 5. Shell open

Chỉ cho mở:

- Folder A.
- Folder B.
- File log.
- Vị trí file lỗi.

Không cho frontend chạy lệnh shell tùy ý.

## 6. Long path

Windows có giới hạn đường dẫn lịch sử. Ứng dụng cần:

- Dùng API hỗ trợ long path.
- Test prefix `\\?\` nếu cần.
- Không hiển thị prefix kỹ thuật cho người dùng.
- Báo lỗi rõ khi filesystem hoặc ứng dụng khác không hỗ trợ.

## 7. Case-insensitive filesystem

NTFS thường không phân biệt hoa thường ở cách dùng phổ thông.

Phải phát hiện:

```text
Report.docx
report.docx
```

Nếu hai bên có collision theo comparison key, không tự động đồng bộ.

## 8. Reserved names

Các tên như:

```text
CON
PRN
AUX
NUL
COM1
LPT1
```

có thể gây lỗi. Cần validate trước khi tạo file ở đích.

## 9. File locking

Windows thường khóa file đang mở.

Cần map lỗi sharing violation thành message thân thiện. Có thể retry ngắn, nhưng không dùng kỹ thuật ép copy gây rủi ro trong MVP.

## 10. Recycle Bin

Có thể tích hợp sau bằng Windows API hoặc crate phù hợp.

Không dùng `std::fs::remove_file` cho delete mode an toàn. Tuy vậy, Recycle Bin không thay thế journal và backup.

## 11. Volume identity

Ký tự ổ đĩa có thể thay đổi. Cần lưu:

- Volume serial.
- Volume label.
- File system.
- Expected root.
- Last seen drive letter.

Khi cắm USB:

1. Detect volume.
2. Match serial.
3. Validate root.
4. Prompt chạy profile.
5. Không tự chạy nếu chưa được user bật.

## 12. Startup và system tray

Giai đoạn sau:

- Start with Windows.
- Minimize to tray.
- Tray menu.
- Badge khi có lỗi.
- Notification khi xong.

Không chạy silent sync có xóa nếu không có xác nhận policy rõ.

## 13. Installer

Nên cung cấp:

- NSIS `.exe` cho người dùng phổ thông.
- MSI cho doanh nghiệp nếu cần.

Installer cần:

- Version rõ.
- Uninstall sạch.
- Không xóa database người dùng nếu chưa hỏi.
- Code signing khi phát hành chính thức.
- Upgrade giữ settings.

## 14. Auto update

Có thể dùng updater của Tauri.

Yêu cầu:

- Signed update.
- Release channel stable/beta.
- Không update giữa lúc sync.
- Hoãn update nếu có recovery pending.
- Changelog.

## 15. Cấu hình build

Tách:

- Debug.
- Release.
- Portable nếu hỗ trợ.
- Logging level.
- Feature flags.

Không ship symbol hoặc log nhạy cảm trong release không cần thiết.

## 16. Windows Defender và antivirus

Ứng dụng đọc nhiều file có thể bị antivirus kiểm tra.

Cần:

- Không cố né antivirus.
- Không yêu cầu người dùng tắt Defender.
- Giới hạn concurrency.
- Retry lỗi tạm thời.
- Ký code khi phát hành.

## 17. Tích hợp Task Scheduler

Nếu cần lịch chạy đáng tin cậy:

- Có thể dùng Windows Task Scheduler hoặc scheduler trong app.
- Nếu app không chạy, scheduler nội bộ không hoạt động.
- Task Scheduler phù hợp hơn cho lịch chính xác nhưng phức tạp hơn.

Giai đoạn đầu có thể chỉ chạy khi app đang mở.

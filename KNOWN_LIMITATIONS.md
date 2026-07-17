# Known limitations — FolderSync Desktop 0.1.0

Danh sách giới hạn công bố cho bản đầu (tham chiếu `15-Definition-of-Done.md` §6 và trạng thái code hiện tại).

## Nền tảng

- **Chỉ Windows** 10/11. macOS / Linux chưa được hỗ trợ chính thức.
- Đường dẫn dài Windows, ACL, Alternate Data Streams: **chưa** bảo toàn đầy đủ.

## Chế độ đồng bộ

| Mode | Trạng thái |
|---|---|
| Cập nhật A → B (mới hơn) | **Ổn định (MVP)** |
| Chỉ copy file thiếu | **Ổn định (MVP)** |
| Chỉ kiểm tra (verify) | Ổn định (không ghi) |
| Mirror A → B (có xóa) | **Thử nghiệm** — có xóa; dùng backup/Recycle Bin nhưng cần review plan kỹ |
| Hai chiều (two-way) | **Thử nghiệm** — planner + snapshot có; **chưa** thực thi đầy đủ conflict |

### Two-way / xung đột

Engine **chưa hỗ trợ** các action:

- `conflict`
- `keep_both`
- `rename_in_a` / `rename_in_b`

Ứng dụng sẽ **từ chối chạy đồng bộ** nếu plan còn mục đã chọn thuộc các action trên. Hãy bỏ chọn, đổi mode, hoặc chờ bản sau.

## An toàn dữ liệu

- **Không** thay thế phần mềm backup / versioning chuyên dụng.
- File đang được ứng dụng khác khóa có thể copy thất bại.
- **Chưa** dùng VSS (Volume Shadow Copy) cho file đang mở.
- **Chưa** delta copy / sparse file / dedup.
- **Chưa** realtime filesystem watcher.

## Tự động hóa

- Scheduler phát sự kiện đến UI; không silent-delete.
- USB drive binding / tray / autostart: dùng được nhưng chưa hardening production (notification đầy đủ, lock profile, v.v.).

## Mạng & cloud

- **Không** đồng bộ cloud, LAN agent, SFTP, hay multi-device mesh.

## Phát hành

- Installer MSI/NSIS đã cấu hình build; **chưa** code signing / auto-update bắt buộc.
- QA drill production (disk full, USB rút giữa chừng, 100k file formal) chưa hoàn tất checklist.

## Khuyến nghị dùng an toàn

1. Ưu tiên mode **Cập nhật A → B** hoặc **Chỉ copy file thiếu**.
2. Luôn **xem trước plan** và bỏ chọn mục không muốn.
3. Có bản sao lưu quan trọng **ngoài** FolderSync trước khi dùng Mirror.
4. Không trỏ A/B vào thư mục hệ thống Windows hoặc ổ đang sync cloud (OneDrive conflict).

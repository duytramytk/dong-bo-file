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
| Hai chiều (two-way) | **Thử nghiệm** — planner + snapshot + resolve conflict / KeepBoth |

### Two-way / xung đột

- Policy profile: Prefer A / Prefer B / Keep Both / Newer Wins được áp khi **tạo plan**.
- Policy **Hỏi mỗi lần**: mục `conflict` hiện nút resolve trên plan (Ưu tiên A/B, Giữ cả hai, Bỏ qua).
- **KeepBoth**: giữ bản A ở tên gốc (đồng bộ sang B); bản B lưu dạng `name.conflict-from-B.<stamp>.ext` trên cả hai phía.
- Engine **chưa hỗ trợ** `rename_in_a` / `rename_in_b` như action độc lập.
- Ứng dụng **từ chối chạy** nếu plan còn `conflict` chưa giải quyết (hoặc rename chưa hỗ trợ).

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

# 10 — Development Roadmap

## Giai đoạn 0 — Khởi tạo

### Mục tiêu

Có project chạy được, build installer và có CI cơ bản.

### Công việc

- Tạo Tauri 2 project.
- Chọn frontend stack.
- Thiết lập TypeScript.
- Thiết lập Rust formatting và lint.
- Thiết lập logging.
- Thiết lập SQLite migration.
- Thiết lập test.
- Thiết lập GitHub Actions hoặc CI tương đương.
- Tạo design tokens.
- Tạo error model.

### Kết quả

Ứng dụng mở được, gọi được command Rust, đọc/ghi SQLite.

## Giai đoạn 1 — Profile và path validation

- CRUD profile.
- Chọn folder.
- Validate nested folder.
- Validate permission.
- Exclude rules.
- Lưu setting.
- Màn hình profile list.

## Giai đoạn 2 — Scanner

- Walk directory.
- Normalize path.
- Persist scan entries.
- Cancel scan.
- Progress event.
- Handle permission denied.
- Unit test path cases.
- Performance test 100.000 file giả lập.

## Giai đoạn 3 — Comparer và Plan

- Pair entries.
- Compare metadata.
- Hash BLAKE3 có điều kiện.
- Tạo plan.
- Summary.
- Pagination.
- Preview UI.
- Filter và selection.

## Giai đoạn 4 — Sync MVP

- Create directory.
- Copy A → B.
- Replace A → B.
- Temp file.
- Progress bytes.
- Cancel safe.
- Retry.
- Action log.
- Session result.

## Giai đoạn 5 — An toàn

- Disk space check.
- Journal.
- Startup recovery.
- Plan stale check.
- Verify after copy.
- Cleanup temp.
- Thử nghiệm crash injection.

## Giai đoạn 6 — Lịch sử và diagnostics

- History list.
- Session detail.
- Retry failed.
- Export report.
- Log viewer.
- Diagnostic bundle.

## Giai đoạn 7 — Mirror và delete

- Delete preview.
- Risk thresholds.
- Backup retention.
- Recycle Bin hoặc internal trash.
- Rollback cơ bản.
- Test xóa quy mô lớn.

## Giai đoạn 8 — Two-way

- Snapshot.
- Tombstone.
- Conflict detection.
- Keep both.
- Conflict UI.
- Baseline first run.
- Extensive matrix tests.

## Giai đoạn 9 — Automation

- Scheduler.
- USB detection.
- Tray.
- Notifications.
- Run on startup.
- Lock profile.
- Queued jobs.

## Giai đoạn 10 — Release hardening

- Installer.
- Auto update.
- Code signing.
- Performance tuning.
- Accessibility.
- Localization.
- Security review.
- Recovery drills.
- Documentation.

## Ưu tiên MVP

Không thêm các tính năng sau trước khi copy an toàn ổn định:

- Cloud.
- LAN.
- SFTP.
- Diff nội dung.
- Merge tự động.
- Đồng bộ realtime.
- Nhiều theme.
- Plugin system.

## Backlog kỹ thuật

- Abstraction storage provider.
- Sparse file.
- Preserve ACL.
- Preserve alternate data streams.
- VSS snapshot.
- Delta copy.
- Chunk deduplication.
- Network throttling.
- Checksum cache.
- Rust async file I/O benchmarking.

## Milestone chất lượng

Mỗi milestone chỉ hoàn tất khi:

- Có unit test.
- Có integration test chính.
- Không có lint error.
- Không có panic path rõ ràng.
- Error message đã map.
- Có migration nếu thay schema.
- Có tài liệu cập nhật.

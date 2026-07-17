# 15 — Definition of Done

## 1. Definition of Done cho một tính năng

Một tính năng chỉ hoàn thành khi:

- Yêu cầu đã rõ.
- Code đã merge.
- Có unit test.
- Có integration test nếu liên quan filesystem hoặc DB.
- Không có lint warning.
- Error được map.
- UI có loading, empty và error state.
- Có log cần thiết.
- Có migration nếu schema đổi.
- Tài liệu cập nhật.
- Không phá backward compatibility ngoài kế hoạch.
- Đã test trên Windows.

## 2. Definition of Done cho Scanner

- Quét được A và B.
- Exclude hoạt động.
- Cancel hoạt động.
- Không follow symlink mặc định.
- Permission denied không crash.
- Path normalization có test.
- 100.000 file không làm UI treo.
- Scan entry được batch insert.
- Progress không spam IPC.

## 3. Definition of Done cho Planner

- Tất cả state cơ bản có test.
- Plan ổn định và deterministic.
- Có summary đúng.
- Pagination.
- Selection được lưu.
- Risk level.
- Plan stale metadata.
- Không tạo action xóa ở MVP.

## 4. Definition of Done cho Sync MVP

- Copy qua temp.
- Replace an toàn.
- Hủy an toàn.
- Disk full được phát hiện.
- Device removed được báo.
- File locked được báo.
- Session và action log đầy đủ.
- Không còn temp sau thành công.
- Recovery nhận session đang chạy.
- 10.000 file test thành công.
- Không dùng `unwrap()` trong path chính.

## 5. Release checklist

### Build

- Version đúng.
- Changelog.
- Release build.
- Installer.
- Signature.
- Virus scan nội bộ.
- Dependency audit.

### Data safety

- Crash injection pass.
- Cancel pass.
- Disk full pass.
- USB removal pass.
- Plan stale pass.
- Recovery pass.
- Migration pass.

### UX

- Dark mode.
- 125–200% scaling.
- Keyboard.
- Long path display.
- Large list.
- Error message.
- Export log.

### Documentation

- README.
- Privacy.
- Known limitations.
- Backup warning.
- Upgrade instructions.
- Troubleshooting.

## 6. Known limitations cần công bố ở bản đầu

- Chỉ Windows.
- Chưa two-way.
- Chưa delete/mirror.
- Chưa preserve ACL.
- Chưa cloud.
- Chưa realtime watcher.
- Chưa delta copy.
- Chưa đảm bảo copy file đang mở.
- Chưa thay thế phần mềm backup phiên bản.

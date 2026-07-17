# 06 — Sync Engine and Conflict Resolution

## 1. Trách nhiệm của sync engine

- Nhận một plan đã khóa.
- Xác minh plan còn hợp lệ.
- Sắp xếp action.
- Kiểm tra dependency.
- Thực thi an toàn.
- Ghi journal.
- Gửi progress.
- Xử lý retry.
- Dừng theo cancellation token.
- Cập nhật snapshot sau thành công.

## 2. Các loại action

```text
CreateDirectory
CopyAToB
CopyBToA
ReplaceAToB
ReplaceBToA
DeleteFromA
DeleteFromB
RenameInA
RenameInB
KeepBoth
Skip
Conflict
Error
```

MVP cần:

- `CreateDirectory`
- `CopyAToB`
- `ReplaceAToB`
- `Skip`
- `Error`

## 3. Thứ tự action

Thứ tự an toàn:

1. Tạo directory.
2. Sao chép file mới.
3. Thay thế file.
4. Xử lý rename.
5. Xóa file.
6. Xóa directory rỗng.
7. Cleanup backup theo retention.

Không xóa trước khi copy thành công nếu các action có liên hệ.

## 4. Plan stale check

Trước khi thực hiện mỗi action hoặc từng batch:

- Kiểm tra nguồn còn tồn tại.
- Kiểm tra size và modified time khớp plan.
- Kiểm tra đích không thay đổi ngoài dự kiến.
- Nếu plan có hash thì có thể xác minh hash.
- Kiểm tra volume còn kết nối.

Nếu khác:

- Đánh dấu `PlanStale`.
- Không tự ghi đè.
- Cho phép rescan riêng file hoặc toàn profile.

## 5. Copy an toàn

Quy trình:

```text
Prepare destination directory
→ Create temp file in destination directory
→ Stream copy
→ Flush
→ Verify
→ Backup existing destination if replacing
→ Atomic rename temp to final
→ Update metadata if policy requires
→ Commit journal
→ Cleanup backup later
```

File tạm nên nằm cùng filesystem với file đích để rename atomic dễ hơn.

Ví dụ:

```text
report.pdf
.report.pdf.foldersync.01JABC.tmp
```

## 6. Buffer và tốc độ

- Buffer 1–8 MB là điểm khởi đầu.
- Không đặt buffer quá lớn cho nhiều worker.
- Có thể đo tốc độ theo rolling average.
- Có thể tự điều chỉnh số worker theo loại ổ đĩa sau này.
- Không giới hạn tốc độ trong MVP trừ khi cần.

## 7. Retry policy

Retry chỉ phù hợp với lỗi tạm thời:

- Sharing violation.
- Temporary network error.
- Device busy.
- Antivirus lock ngắn.

Không retry vô hạn.

Ví dụ:

```text
retry 1: 250 ms
retry 2: 1 s
retry 3: 3 s
```

Permission denied hoặc disk full thường không nên retry tự động nhiều lần.

## 8. Conflict detection cho two-way

Cần snapshot lần sync thành công trước.

Ký hiệu:

- `A0`, `B0`: snapshot cũ.
- `A1`, `B1`: trạng thái hiện tại.

Quy tắc:

- A1 != A0, B1 == B0 → A thay đổi.
- A1 == A0, B1 != B0 → B thay đổi.
- A1 != A0, B1 != B0 → cả hai thay đổi.
- A1 missing, B1 == B0 → A xóa.
- A1 missing, B1 != B0 → conflict xóa/sửa.
- A1 và B1 mới cùng path → so hash; khác thì conflict.

## 9. Giữ cả hai bản

Khi `KeepBoth`:

- Chọn bản chính theo policy.
- Đổi tên bản còn lại.
- Tạo tên deterministic.
- Tránh collision.
- Giữ extension đúng.

Ví dụ:

```text
document.conflict-from-B.20260710-083000.docx
```

## 10. Xóa an toàn

Không `remove_file()` trực tiếp trong chế độ an toàn.

Các lựa chọn:

1. Chuyển vào thư mục rollback nội bộ.
2. Dùng Recycle Bin trên Windows.
3. Đánh dấu pending delete và xóa sau retention.

MVP nên chưa hỗ trợ xóa tự động.

## 11. Pause và Resume

Pause chỉ nên xảy ra ở safe point giữa các chunk hoặc action.

Khi pause:

- Không bắt đầu action mới.
- Có thể tạm dừng sau chunk copy.
- Giữ file handle nếu an toàn hoặc đóng và lưu offset.
- Resume copy theo offset là tính năng nâng cao; MVP có thể chỉ pause giữa file.

## 12. Tính idempotent

Mỗi action cần có trạng thái rõ:

- Pending.
- Running.
- Prepared.
- Copied.
- Verified.
- Committed.
- Failed.
- Cancelled.

Nếu app crash sau rename nhưng trước update DB, recovery phải nhận ra file đích đã đúng và đánh dấu commit thay vì copy lại mù quáng.

## 13. Directory metadata

MVP chỉ cần tạo directory để chứa file.

Các tính năng sau:

- Preserve modified time của directory.
- Preserve ACL.
- Preserve attributes.
- Preserve hidden/system flags.

## 14. Đồng bộ file lớn

- Streaming.
- Progress theo bytes.
- Cancel check mỗi chunk.
- Không tính hash hai lần nếu có thể piggyback trong lúc copy.
- Sau copy, so hash nguồn đã tính với hash đích được tính trong quá trình ghi hoặc đọc lại tùy mức an toàn.

## 15. Kết quả action

Mỗi action trả:

```rust
pub struct ActionResult {
    pub status: ActionStatus,
    pub bytes_processed: u64,
    pub source_hash: Option<String>,
    pub destination_hash: Option<String>,
    pub warning: Option<AppWarning>,
}
```

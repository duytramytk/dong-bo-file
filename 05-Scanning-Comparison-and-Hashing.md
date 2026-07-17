# 05 — Scanning, Comparison and Hashing

## 1. Mục tiêu

Scanner phải nhanh, không treo UI, chịu được lỗi cục bộ và không dừng toàn bộ chỉ vì một file không đọc được.

Comparer phải giảm số lần đọc dữ liệu thật nhưng vẫn tránh kết luận sai trong tình huống rủi ro.

## 2. Pipeline quét

```text
Validate roots
→ Load exclude rules
→ Walk directory
→ Read metadata
→ Normalize relative path
→ Create comparison key
→ Persist batch
→ Report progress
→ Finalize scan
```

## 3. Validate roots

Trước quét phải kiểm tra:

- A và B tồn tại.
- A và B là thư mục.
- A != B.
- A không nằm trong B và ngược lại.
- Không chọn chính thư mục backup nội bộ.
- Có quyền đọc.
- Nếu sync có ghi thì đích có quyền ghi.
- Root không phải đường dẫn nguy hiểm nếu policy cấm.

## 4. Chuẩn hóa đường dẫn

Ví dụ:

```text
A = C:\Users\Tuyen\Documents
File = C:\Users\Tuyen\Documents\Work\Report.docx
Relative = Work\Report.docx
Comparison key = work/report.docx
```

`comparison_key` có thể case-fold trên Windows, nhưng phải giữ `relative_path` gốc để hiển thị.

Cần xử lý:

- `.` và `..`
- Separator `/` và `\`
- Unicode normalization
- Tên có dấu chấm cuối hoặc khoảng trắng cuối
- Reserved names trên Windows
- Long path
- Case collision

## 5. Symlink và reparse point

Mặc định:

- Không follow symlink.
- Ghi nhận symlink là entry riêng hoặc bỏ qua theo policy.
- Không đi vào junction.
- Phát hiện vòng lặp nếu người dùng bật follow.

Đối với Windows, cần chú ý junction và reparse point vì chúng có thể dẫn sang volume khác hoặc tạo vòng lặp.

## 6. Quy tắc so sánh cơ bản

### 6.1. Chỉ có một bên

- Chỉ có A: `OnlyA`.
- Chỉ có B: `OnlyB`.

### 6.2. Cùng tồn tại

So sánh theo thứ tự:

1. Entry type.
2. Size.
3. Modified time với tolerance.
4. File ID nếu dùng được.
5. Hash khi cần.

### 6.3. Tolerance timestamp

Một số filesystem có độ phân giải thời gian khác nhau. Không nên so sánh timestamp tuyệt đối nếu volume có độ phân giải thấp.

Cần policy:

```text
same_time = abs(a.modified_ns - b.modified_ns) <= tolerance_ns
```

Tolerance có thể phụ thuộc filesystem hoặc cấu hình.

## 7. Khi nào cần hash

Tính BLAKE3 khi:

- Size giống nhưng timestamp khác và cần xác định nội dung.
- Timestamp giống nhưng profile bật strict verify.
- Phát hiện conflict.
- Xác minh sau copy.
- Snapshot thiếu dữ liệu đáng tin cậy.
- Người dùng chọn Verify Only chính xác.
- File có nguy cơ timestamp bị giữ nguyên sau chỉnh sửa.

Không cần hash khi:

- File chỉ tồn tại một bên và chỉ cần copy.
- Size khác rõ ràng.
- Plan không cần phân biệt nội dung.
- File quá lớn và policy cho phép dùng quick compare.

## 8. Hash streaming

Không đọc toàn bộ file vào RAM.

Pseudo-code:

```rust
let mut file = File::open(path)?;
let mut hasher = blake3::Hasher::new();
let mut buffer = vec![0u8; 1024 * 1024];

loop {
    let n = file.read(&mut buffer)?;
    if n == 0 { break; }
    hasher.update(&buffer[..n]);
    cancellation.check()?;
}
```

## 9. Fast fingerprint tùy chọn

Có thể thêm fingerprint nhanh:

- Size.
- Hash block đầu.
- Hash block giữa.
- Hash block cuối.

Chỉ dùng để giảm số file cần full hash, không dùng làm bằng chứng tuyệt đối cho tính toàn vẹn.

## 10. Scan consistency

File có thể thay đổi trong lúc scan. Cần lưu:

- Size trước.
- Modified time trước.
- Size sau nếu hash.
- Modified time sau nếu hash.

Nếu metadata thay đổi trong lúc đọc:

- Đánh dấu `unstable`.
- Retry tối đa giới hạn.
- Nếu vẫn thay đổi, không đưa vào action tự động.

## 11. Loại file

Entry type:

- Regular file.
- Directory.
- Symlink.
- Junction/reparse.
- Other.
- Inaccessible.

MVP có thể chỉ đồng bộ regular file và tạo directory.

## 12. Batch database

Không insert từng record bằng transaction riêng.

Đề xuất:

- Batch 500–2000 entries.
- Một transaction mỗi batch.
- Progress cập nhật theo batch.
- Dùng prepared statement.

## 13. Progress

Scan progress khó biết tổng trước khi quét xong. UI nên hiển thị:

- Số file đã quét.
- Dung lượng đã ghi nhận.
- Thư mục hiện tại.
- Thời gian đã chạy.
- Spinner thay vì phần trăm ở giai đoạn đầu.

Sau khi có số lượng từ hai bên, comparer có thể hiển thị phần trăm.

## 14. Trường hợp đặc biệt

- File bị xóa giữa lúc quét: bỏ qua và ghi warning.
- File xuất hiện sau scan: plan stale check sẽ phát hiện.
- File khóa: metadata có thể đọc nhưng content không đọc.
- Permission denied: ghi lỗi theo path.
- Path quá dài: dùng Windows long-path support hoặc báo rõ.
- Case collision: bắt buộc conflict.
- Sparse file: tránh mở rộng ngoài ý muốn nếu copy theo cách không hỗ trợ sparse.
- Alternate data streams: công bố chưa hỗ trợ trong MVP.

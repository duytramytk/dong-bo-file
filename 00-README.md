# FolderSync Desktop — Bộ tài liệu triển khai

## 1. Mục tiêu dự án

FolderSync Desktop là ứng dụng Windows dùng **Tauri + Rust + HTML/CSS/JavaScript** để đồng bộ hai thư mục theo cách an toàn, có thể xem trước thay đổi trước khi chạy và có khả năng khôi phục khi xảy ra lỗi.

Ứng dụng ưu tiên bốn yếu tố:

1. **An toàn dữ liệu**: không ghi đè hoặc xóa trực tiếp khi chưa có kế hoạch và bản sao dự phòng.
2. **Minh bạch**: mọi hành động đều được hiển thị trước khi thực hiện.
3. **Hiệu năng**: quét nhanh thư mục lớn, hạn chế tính hash không cần thiết.
4. **Khả năng phục hồi**: hỗ trợ tiếp tục, rollback và khôi phục phiên bị gián đoạn.

## 2. Phạm vi nền tảng

Phiên bản đầu tập trung vào Windows 10 và Windows 11.

Kiến trúc vẫn cần tránh phụ thuộc quá sâu vào Windows để có thể mở rộng sang macOS và Linux sau này. Các tính năng phụ thuộc hệ điều hành phải được tách thành module riêng.

## 3. Công nghệ đề xuất

- Desktop shell: Tauri 2
- Backend: Rust
- Frontend: HTML, CSS, TypeScript hoặc JavaScript
- Cơ sở dữ liệu: SQLite
- Async runtime: Tokio
- Quét thư mục: `ignore` hoặc `walkdir`
- Hash: BLAKE3
- Serialize: Serde
- Log: `tracing`
- Theo dõi thay đổi: `notify`
- Đóng gói Windows: MSI và NSIS

## 4. Danh sách tài liệu

| File | Nội dung |
|---|---|
| `01-Product-Requirements.md` | Yêu cầu nghiệp vụ và phạm vi sản phẩm |
| `02-User-Flows-and-Sync-Modes.md` | Luồng người dùng và các chế độ đồng bộ |
| `03-Technical-Architecture.md` | Kiến trúc frontend, backend, IPC và tiến trình |
| `04-Data-Model-and-SQLite-Schema.md` | Mô hình dữ liệu và schema SQLite |
| `05-Scanning-Comparison-and-Hashing.md` | Quét, so sánh metadata và tính hash |
| `06-Sync-Engine-and-Conflict-Resolution.md` | Máy đồng bộ và xử lý xung đột |
| `07-Safety-Rollback-and-Recovery.md` | Ghi file an toàn, rollback và recovery |
| `08-UI-UX-Specification.md` | Đặc tả giao diện chi tiết |
| `09-Windows-and-Tauri-Integration.md` | Tích hợp Windows và cấu hình Tauri |
| `10-Development-Roadmap.md` | Lộ trình phát triển theo giai đoạn |
| `11-Testing-and-QA-Plan.md` | Chiến lược kiểm thử |
| `12-Security-and-Privacy.md` | Bảo mật, quyền truy cập và dữ liệu riêng tư |
| `13-Observability-and-Error-Handling.md` | Log, lỗi, chẩn đoán và báo cáo |
| `14-AI-Coding-Prompt.md` | Prompt tổng cho Codex hoặc AI agent |
| `15-Definition-of-Done.md` | Tiêu chí hoàn thành và checklist phát hành |

## 5. Phạm vi MVP đề xuất

MVP chỉ nên hỗ trợ:

- Chọn thư mục A và B.
- Đồng bộ một chiều A → B.
- Chế độ chỉ sao chép file mới hoặc file mới hơn.
- Không xóa tự động.
- Xem trước toàn bộ kế hoạch.
- Bỏ chọn từng hành động.
- Hiển thị tiến trình.
- Ghi log và lịch sử.
- Sao chép qua file tạm rồi đổi tên.
- Kiểm tra dung lượng trước khi chạy.
- Hủy tác vụ an toàn.

Không nên đưa đồng bộ hai chiều, lịch chạy tự động, theo dõi thời gian thực và rollback hoàn chỉnh vào MVP đầu tiên.

## 6. Nguyên tắc phát triển

- Rust là nơi chứa toàn bộ logic nghiệp vụ.
- Frontend chỉ hiển thị trạng thái và gửi ý định người dùng.
- Không để frontend tự quyết định hành động đồng bộ.
- Mọi phiên đồng bộ đều phải tạo `sync_plan` trước.
- Mọi thao tác nguy hiểm đều phải có log.
- Không dùng `unwrap()` trong code production.
- Không gửi hàng nghìn sự kiện IPC nhỏ nếu có thể gom thành batch.
- Không ghi đè file đích trực tiếp.
- Không đi theo symbolic link theo mặc định.
- Không tin tuyệt đối vào `modified_time`; cần snapshot hoặc hash khi cần.

## 7. Cấu trúc repository đề xuất

```text
folder-sync/
├── src/
│   ├── app/
│   ├── components/
│   ├── pages/
│   ├── stores/
│   ├── api/
│   ├── types/
│   └── styles/
├── src-tauri/
│   ├── src/
│   │   ├── commands/
│   │   ├── domain/
│   │   ├── services/
│   │   ├── infrastructure/
│   │   ├── database/
│   │   ├── platform/
│   │   ├── jobs/
│   │   └── main.rs
│   ├── migrations/
│   ├── capabilities/
│   ├── tauri.conf.json
│   └── Cargo.toml
├── docs/
├── tests/
├── scripts/
├── package.json
└── README.md
```

## 8. Thứ tự đọc tài liệu

1. Đọc `01-Product-Requirements.md`.
2. Chốt phạm vi MVP.
3. Đọc `03-Technical-Architecture.md`.
4. Thiết kế database theo `04-Data-Model-and-SQLite-Schema.md`.
5. Cài scanner và comparer.
6. Cài sync engine.
7. Sau đó mới hoàn thiện UI, rollback, scheduling và watcher.

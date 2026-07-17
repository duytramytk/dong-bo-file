# 03 — Technical Architecture

## 1. Nguyên tắc kiến trúc

- Domain logic độc lập Tauri.
- IPC chỉ là adapter.
- Database không chứa logic nghiệp vụ.
- Mỗi phiên quét và đồng bộ là một job có ID.
- Job hỗ trợ cancel, progress và recovery.
- Frontend không nắm quyền trực tiếp với filesystem.
- Payload IPC lớn phải phân trang hoặc stream bằng event có batch.

## 2. Sơ đồ tổng thể

```text
Frontend
  ├── Pages
  ├── Components
  ├── State Store
  ├── IPC Client
  └── Virtualized Tables
          │
          │ Tauri Commands / Events
          ▼
Application Layer
  ├── Profile Commands
  ├── Scan Commands
  ├── Plan Commands
  ├── Sync Commands
  └── History Commands
          │
          ▼
Domain Layer
  ├── Path Model
  ├── File State
  ├── Compare Rules
  ├── Sync Plan
  ├── Conflict Rules
  └── Safety Policies
          │
          ▼
Services
  ├── Scanner
  ├── Comparer
  ├── Hasher
  ├── Planner
  ├── Executor
  ├── Verifier
  ├── Rollback
  └── Recovery
          │
          ├── SQLite Repository
          ├── Filesystem Adapter
          ├── Windows Adapter
          └── Logging
```

## 3. Module Rust đề xuất

```text
src-tauri/src/
├── main.rs
├── lib.rs
├── app_state.rs
├── commands/
│   ├── profile_commands.rs
│   ├── scan_commands.rs
│   ├── plan_commands.rs
│   ├── sync_commands.rs
│   ├── history_commands.rs
│   └── recovery_commands.rs
├── domain/
│   ├── ids.rs
│   ├── path.rs
│   ├── file_entry.rs
│   ├── sync_mode.rs
│   ├── sync_action.rs
│   ├── conflict.rs
│   ├── policy.rs
│   └── error.rs
├── services/
│   ├── scanner.rs
│   ├── comparer.rs
│   ├── hasher.rs
│   ├── planner.rs
│   ├── executor.rs
│   ├── verifier.rs
│   ├── rollback.rs
│   ├── recovery.rs
│   └── disk_space.rs
├── jobs/
│   ├── job_manager.rs
│   ├── progress.rs
│   ├── cancellation.rs
│   └── worker_pool.rs
├── database/
│   ├── connection.rs
│   ├── migrations.rs
│   ├── profile_repository.rs
│   ├── session_repository.rs
│   ├── plan_repository.rs
│   └── snapshot_repository.rs
├── platform/
│   ├── filesystem.rs
│   ├── windows.rs
│   ├── removable_drive.rs
│   └── trash.rs
└── telemetry/
    ├── logging.rs
    └── diagnostics.rs
```

## 4. AppState

`AppState` giữ các dependency dùng chung:

```rust
pub struct AppState {
    pub db: Database,
    pub jobs: JobManager,
    pub settings: SettingsService,
}
```

Không nên đặt toàn bộ state mutable trong một `Mutex` lớn. Nên tách lock theo phạm vi và dùng repository có connection pool hoặc serialized access rõ ràng.

## 5. Tauri Commands

Ví dụ nhóm command:

```text
profile_create
profile_update
profile_delete
profile_list
profile_validate_paths

scan_start
scan_cancel
scan_status

plan_get_summary
plan_list_items
plan_update_selection

sync_start
sync_pause
sync_resume
sync_cancel
sync_status

history_list_sessions
history_get_session
history_retry_failed

recovery_list_interrupted
recovery_resume
recovery_cleanup
```

Command dài nên trả về `job_id` ngay, không chờ toàn bộ tác vụ.

## 6. Tauri Events

Event từ backend:

```text
scan://progress
scan://completed
scan://failed

sync://progress
sync://action-completed
sync://completed
sync://failed

drive://connected
drive://removed

recovery://detected
```

Event progress nên gửi theo nhịp 100–300 ms, không gửi mỗi file một event khi xử lý rất nhanh.

Ví dụ payload:

```json
{
  "jobId": "01J...",
  "phase": "copying",
  "processedFiles": 1840,
  "totalFiles": 12000,
  "processedBytes": 842812345,
  "totalBytes": 4000000000,
  "currentPath": "Documents/report.pdf",
  "errors": 2
}
```

## 7. Job Manager

Mỗi job gồm:

- Job ID.
- Type: scan, hash, sync, verify, rollback.
- Status.
- Cancellation token.
- Pause token nếu hỗ trợ.
- Progress state.
- Profile ID.
- Session ID.
- Start time.

Không cho chạy đồng thời hai sync job trên cùng profile. Có thể cho phép scan profile khác nếu disk I/O không bị quá tải.

## 8. Concurrency

### 8.1. Scan

Có thể quét A và B song song.

### 8.2. Hash

Dùng concurrency giới hạn theo CPU và ổ đĩa. Không mặc định hash quá nhiều file cùng lúc trên HDD.

### 8.3. Copy

Dùng số worker nhỏ, ví dụ 2–4. Copy song song quá nhiều có thể làm HDD chậm hơn.

### 8.4. Database

Ghi action theo batch. Không commit mỗi vài byte. Tuy nhiên journal phải đủ để recovery.

## 9. Đường dẫn

Không dùng string đơn thuần cho mọi logic. Nên có kiểu domain:

```rust
pub struct NormalizedRelativePath(String);
```

Yêu cầu:

- Không chứa `..`.
- Không absolute.
- Không rỗng.
- Chuẩn hóa separator.
- Giữ nguyên tên hiển thị gốc nếu cần.
- Xử lý case folding theo filesystem.
- Có key phục vụ so sánh nhưng vẫn giữ path thực.

## 10. Error Model

Nên có enum lỗi domain:

```rust
pub enum AppError {
    InvalidPath,
    NestedFolders,
    PermissionDenied,
    SourceMissing,
    DestinationMissing,
    DiskFull,
    FileLocked,
    PathTooLong,
    Io,
    Database,
    Cancelled,
    Conflict,
    PlanStale,
    VerificationFailed,
}
```

Mỗi lỗi có:

- Code ổn định.
- Message kỹ thuật.
- Message thân thiện.
- Path liên quan.
- Có retry được không.
- Severity.
- Cause chain.

## 11. Frontend State

Tách store:

- `profileStore`
- `scanStore`
- `planStore`
- `syncStore`
- `historyStore`
- `settingsStore`

Không lưu hàng trăm nghìn plan item trong state nếu có thể phân trang từ SQLite.

## 12. Khả năng mở rộng

Các adapter nguồn/đích có thể trừu tượng hóa:

```rust
trait StorageProvider {
    fn list(&self, root: &Path) -> Result<Vec<Entry>>;
    fn open_read(&self, path: &Path) -> Result<Reader>;
    fn open_write_temp(&self, path: &Path) -> Result<Writer>;
    fn rename(&self, from: &Path, to: &Path) -> Result<()>;
    fn delete(&self, path: &Path) -> Result<()>;
}
```

MVP chỉ có local filesystem. Thiết kế này giúp mở rộng NAS, SFTP hoặc object storage sau này, nhưng không nên over-engineer ngay từ đầu.

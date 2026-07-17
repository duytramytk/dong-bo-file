# 04 — Data Model and SQLite Schema

## 1. Mục tiêu database

SQLite dùng để lưu:

- Profile.
- Cấu hình.
- Scan session.
- Sync plan.
- Sync session.
- Action log.
- Snapshot file.
- Recovery journal.
- Lỗi.
- Thông tin ổ đĩa liên kết với profile.

Không lưu nội dung file.

## 2. Cấu hình SQLite

Đề xuất:

```sql
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
PRAGMA synchronous = NORMAL;
PRAGMA busy_timeout = 5000;
```

Với journal recovery quan trọng, có thể tăng `synchronous` cho các transaction then chốt.

## 3. Bảng profiles

```sql
CREATE TABLE sync_profiles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    folder_a TEXT NOT NULL,
    folder_b TEXT NOT NULL,
    sync_mode TEXT NOT NULL,
    conflict_policy TEXT NOT NULL,
    delete_policy TEXT NOT NULL,
    verify_policy TEXT NOT NULL,
    follow_symlinks INTEGER NOT NULL DEFAULT 0,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    last_success_at INTEGER,
    UNIQUE(name)
);
```

## 4. Bảng exclude_rules

```sql
CREATE TABLE exclude_rules (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    pattern TEXT NOT NULL,
    rule_order INTEGER NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id) ON DELETE CASCADE
);

CREATE INDEX idx_exclude_rules_profile
ON exclude_rules(profile_id, rule_order);
```

## 5. Bảng scan_sessions

```sql
CREATE TABLE scan_sessions (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    status TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    files_a INTEGER NOT NULL DEFAULT 0,
    files_b INTEGER NOT NULL DEFAULT 0,
    bytes_a INTEGER NOT NULL DEFAULT 0,
    bytes_b INTEGER NOT NULL DEFAULT 0,
    warning_count INTEGER NOT NULL DEFAULT 0,
    error_count INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id)
);
```

## 6. Bảng scan_entries

Không nhất thiết giữ vĩnh viễn mọi scan entry. Có thể giữ trong SQLite tạm thời để plan lớn không nằm hết trong RAM.

```sql
CREATE TABLE scan_entries (
    scan_id TEXT NOT NULL,
    side TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    comparison_key TEXT NOT NULL,
    absolute_path TEXT NOT NULL,
    entry_type TEXT NOT NULL,
    size_bytes INTEGER,
    modified_ns INTEGER,
    created_ns INTEGER,
    file_id TEXT,
    hash_blake3 TEXT,
    readable INTEGER NOT NULL DEFAULT 1,
    error_code TEXT,
    PRIMARY KEY(scan_id, side, comparison_key),
    FOREIGN KEY(scan_id) REFERENCES scan_sessions(id) ON DELETE CASCADE
);

CREATE INDEX idx_scan_entries_path
ON scan_entries(scan_id, comparison_key);
```

## 7. Bảng sync_plans

```sql
CREATE TABLE sync_plans (
    id TEXT PRIMARY KEY,
    scan_id TEXT NOT NULL,
    profile_id TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    source_revision TEXT,
    selected_count INTEGER NOT NULL DEFAULT 0,
    total_copy_bytes INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY(scan_id) REFERENCES scan_sessions(id),
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id)
);
```

## 8. Bảng sync_plan_items

```sql
CREATE TABLE sync_plan_items (
    id TEXT PRIMARY KEY,
    plan_id TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    comparison_key TEXT NOT NULL,
    action TEXT NOT NULL,
    reason TEXT NOT NULL,
    source_side TEXT,
    destination_side TEXT,
    source_size INTEGER,
    destination_size INTEGER,
    source_modified_ns INTEGER,
    destination_modified_ns INTEGER,
    source_hash TEXT,
    destination_hash TEXT,
    selected INTEGER NOT NULL DEFAULT 1,
    risk_level TEXT NOT NULL DEFAULT 'normal',
    sequence_no INTEGER NOT NULL,
    FOREIGN KEY(plan_id) REFERENCES sync_plans(id) ON DELETE CASCADE
);

CREATE INDEX idx_plan_items_plan_action
ON sync_plan_items(plan_id, action);

CREATE INDEX idx_plan_items_plan_selected
ON sync_plan_items(plan_id, selected);
```

## 9. Bảng sync_sessions

```sql
CREATE TABLE sync_sessions (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    plan_id TEXT NOT NULL,
    status TEXT NOT NULL,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    processed_items INTEGER NOT NULL DEFAULT 0,
    success_items INTEGER NOT NULL DEFAULT 0,
    failed_items INTEGER NOT NULL DEFAULT 0,
    skipped_items INTEGER NOT NULL DEFAULT 0,
    processed_bytes INTEGER NOT NULL DEFAULT 0,
    error_summary TEXT,
    app_version TEXT NOT NULL,
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id),
    FOREIGN KEY(plan_id) REFERENCES sync_plans(id)
);
```

## 10. Bảng sync_actions

```sql
CREATE TABLE sync_actions (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    plan_item_id TEXT NOT NULL,
    sequence_no INTEGER NOT NULL,
    status TEXT NOT NULL,
    started_at INTEGER,
    finished_at INTEGER,
    source_path TEXT,
    destination_path TEXT,
    temp_path TEXT,
    backup_path TEXT,
    bytes_copied INTEGER NOT NULL DEFAULT 0,
    source_hash TEXT,
    destination_hash TEXT,
    error_code TEXT,
    error_message TEXT,
    retry_count INTEGER NOT NULL DEFAULT 0,
    FOREIGN KEY(session_id) REFERENCES sync_sessions(id) ON DELETE CASCADE,
    FOREIGN KEY(plan_item_id) REFERENCES sync_plan_items(id)
);

CREATE INDEX idx_sync_actions_session_status
ON sync_actions(session_id, status);
```

## 11. Bảng file_snapshots

Snapshot là nền tảng của đồng bộ hai chiều.

```sql
CREATE TABLE file_snapshots (
    profile_id TEXT NOT NULL,
    side TEXT NOT NULL,
    comparison_key TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    modified_ns INTEGER,
    hash_blake3 TEXT,
    file_id TEXT,
    last_seen_session_id TEXT NOT NULL,
    tombstone INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY(profile_id, side, comparison_key),
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id) ON DELETE CASCADE
);
```

## 12. Bảng recovery_journal

```sql
CREATE TABLE recovery_journal (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL,
    action_id TEXT NOT NULL,
    phase TEXT NOT NULL,
    original_path TEXT,
    temp_path TEXT,
    backup_path TEXT,
    committed INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY(session_id) REFERENCES sync_sessions(id) ON DELETE CASCADE,
    FOREIGN KEY(action_id) REFERENCES sync_actions(id) ON DELETE CASCADE
);
```

Các phase gợi ý:

- `prepared`
- `backup_created`
- `temp_copy_started`
- `temp_copy_completed`
- `verified`
- `committed`
- `cleanup_completed`

## 13. Bảng drive_bindings

```sql
CREATE TABLE drive_bindings (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    side TEXT NOT NULL,
    volume_serial TEXT,
    volume_label TEXT,
    expected_root TEXT,
    auto_prompt INTEGER NOT NULL DEFAULT 1,
    FOREIGN KEY(profile_id) REFERENCES sync_profiles(id) ON DELETE CASCADE
);
```

Không nên chỉ dựa vào ký tự ổ đĩa vì USB có thể đổi từ E: sang F:.

## 14. Migration

- Mỗi migration là file SQL có số thứ tự.
- Không sửa migration đã phát hành.
- Có bảng `schema_migrations`.
- Backup database trước migration lớn.
- Test migrate từ mọi version được hỗ trợ.
- Không xóa cột quan trọng trực tiếp; tạo bảng mới và copy dữ liệu.

## 15. Chính sách dọn dữ liệu

- Giữ lịch sử session theo số ngày hoặc số lượng.
- Không xóa session đang liên quan recovery.
- Có thể xóa scan entries sau khi plan hết hạn.
- Giữ snapshot của lần sync thành công gần nhất.
- Cho phép export log trước khi dọn.

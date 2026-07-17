//! Smoke end-to-end trên hai thư mục thật (scan → plan → execute).
//! Không cần cửa sổ Tauri. Chạy:
//!   cargo test smoke_e2e -- --nocapture
//!
//! Kết quả folder nằm tại `<repo>/.smoke/run-<uuid>/` (được gitignore).

#[cfg(test)]
mod tests {
    use crate::domain::exclude::ExcludeMatcher;
    use crate::domain::policy::{ConflictPolicy, VerifyPolicy};
    use crate::domain::sync_mode::SyncMode;
    use crate::engine::sync_engine::{execute_action, SafePoint};
    use crate::planner::core::decide_pair;
    use crate::planner::types::{ActionKind, PlanItem, ScanSide};
    use crate::scanner::engine::Scanner;
    use crate::scanner::types::ScanEntry;
    use std::collections::HashMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use std::time::{Duration, SystemTime};

    fn smoke_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .expect("src-tauri parent")
            .join(".smoke")
            .join(format!("run-{}", uuid::Uuid::new_v4()))
    }

    fn write_file(path: &Path, bytes: &[u8], older: bool) {
        if let Some(p) = path.parent() {
            fs::create_dir_all(p).unwrap();
        }
        fs::write(path, bytes).unwrap();
        if older {
            let t = SystemTime::now() - Duration::from_secs(3600);
            // Windows: set_modified cần mở write (File::open chỉ đọc sẽ fail im lặng).
            let f = fs::OpenOptions::new()
                .write(true)
                .open(path)
                .expect("open for mtime");
            f.set_modified(t).expect("set_modified");
        }
    }

    fn scan_side(base: &Path, side: ScanSide) -> Vec<ScanEntry> {
        let cancel = Arc::new(AtomicBool::new(false));
        let scanner = Scanner::new(false, ExcludeMatcher::from_rules(&[]), cancel);
        let mut all = Vec::new();
        scanner
            .scan_side(base, side, |batch, _| {
                all.extend_from_slice(batch);
            })
            .expect("scan");
        all
    }

    fn pair_entries(
        a_entries: Vec<ScanEntry>,
        b_entries: Vec<ScanEntry>,
    ) -> HashMap<String, (Option<ScanEntry>, Option<ScanEntry>)> {
        let mut map: HashMap<String, (Option<ScanEntry>, Option<ScanEntry>)> = HashMap::new();
        for e in a_entries {
            let key = e.comparison_key.clone();
            map.entry(key).or_default().0 = Some(e);
        }
        for e in b_entries {
            let key = e.comparison_key.clone();
            map.entry(key).or_default().1 = Some(e);
        }
        map
    }

    #[allow(clippy::too_many_arguments)]
    fn to_plan_item(
        key: &str,
        a: Option<&ScanEntry>,
        b: Option<&ScanEntry>,
        action: ActionKind,
        reason: &str,
        src: Option<ScanSide>,
        dst: Option<ScanSide>,
        seq: i64,
    ) -> PlanItem {
        let source_size = match src {
            Some(ScanSide::A) => a.and_then(|e| e.size_bytes),
            Some(ScanSide::B) => b.and_then(|e| e.size_bytes),
            None => None,
        };
        PlanItem {
            id: format!("item-{seq}"),
            plan_id: "smoke-plan".into(),
            relative_path: a
                .or(b)
                .map(|e| e.relative_path.clone())
                .unwrap_or_else(|| key.to_string()),
            comparison_key: key.to_string(),
            action,
            reason: reason.to_string(),
            source_side: src,
            destination_side: dst,
            source_size,
            destination_size: match dst {
                Some(ScanSide::A) => a.and_then(|e| e.size_bytes),
                Some(ScanSide::B) => b.and_then(|e| e.size_bytes),
                None => None,
            },
            source_modified_ns: a.and_then(|e| e.modified_ns),
            destination_modified_ns: b.and_then(|e| e.modified_ns),
            source_hash: None,
            destination_hash: None,
            selected: true,
            risk_level: "normal".into(),
            sequence_no: seq,
        }
    }

    fn normalize(p: &str) -> String {
        p.replace('\\', "/")
    }

    /// Smoke đầy đủ: tạo 2 folder thật → quét → plan UpdateAToB → execute → assert.
    #[test]
    fn smoke_e2e_update_a_to_b_real_folders() {
        let root = smoke_root();
        let folder_a = root.join("A");
        let folder_b = root.join("B");
        fs::create_dir_all(&folder_a).unwrap();
        fs::create_dir_all(&folder_b).unwrap();

        write_file(&folder_a.join("only_a.txt"), b"only-from-A", false);
        write_file(&folder_a.join("shared.txt"), b"version-A-newer", false);
        write_file(&folder_a.join("sub").join("nested.txt"), b"nested-A", false);

        write_file(&folder_b.join("shared.txt"), b"version-B-old", true);
        write_file(&folder_b.join("only_b.txt"), b"keep-me-on-B", false);

        println!("=== SMOKE E2E Update A→B ===");
        println!("root: {}", root.display());

        let a_entries = scan_side(&folder_a, ScanSide::A);
        let b_entries = scan_side(&folder_b, ScanSide::B);
        let map = pair_entries(a_entries, b_entries);

        let cancel = AtomicBool::new(false);
        let mut items: Vec<PlanItem> = Vec::new();
        let mut keys: Vec<_> = map.keys().cloned().collect();
        keys.sort();
        for (i, key) in keys.iter().enumerate() {
            let (ref a, ref b) = map[key];
            let d = decide_pair(
                a.as_ref(),
                b.as_ref(),
                SyncMode::UpdateAToB,
                VerifyPolicy::Size,
                ConflictPolicy::AskEveryTime,
                &cancel,
                None,
            )
            .expect("decide_pair");
            println!("  plan: {} -> {:?} ({})", key, d.action, d.reason);
            if d.action.is_actionable() {
                items.push(to_plan_item(
                    key,
                    a.as_ref(),
                    b.as_ref(),
                    d.action,
                    d.reason,
                    d.source_side,
                    d.destination_side,
                    i as i64 + 1,
                ));
            }
        }

        assert!(
            items
                .iter()
                .any(|i| matches!(i.action, ActionKind::CopyAToB)
                    && normalize(&i.relative_path) == "only_a.txt"),
            "phải copy only_a.txt"
        );
        assert!(
            items
                .iter()
                .any(|i| matches!(i.action, ActionKind::ReplaceAToB)
                    && normalize(&i.relative_path) == "shared.txt"),
            "phải replace shared.txt"
        );

        let fa = folder_a.to_string_lossy().into_owned();
        let fb = folder_b.to_string_lossy().into_owned();
        let mut bytes = 0u64;
        for item in &items {
            let mut sink = |_p: SafePoint<'_>| {};
            let r = execute_action(item, &fa, &fb, VerifyPolicy::Size, &cancel, &mut sink)
                .unwrap_or_else(|e| {
                    panic!("execute {} {:?}: {e}", item.relative_path, item.action)
                });
            bytes += r.bytes;
            println!(
                "  exec: {} {:?} bytes={}",
                item.relative_path, item.action, r.bytes
            );
        }

        // Assertions filesystem
        assert_eq!(
            fs::read_to_string(folder_b.join("only_a.txt")).unwrap(),
            "only-from-A"
        );
        assert_eq!(
            fs::read_to_string(folder_b.join("shared.txt")).unwrap(),
            "version-A-newer"
        );
        assert_eq!(
            fs::read_to_string(folder_b.join("sub").join("nested.txt")).unwrap(),
            "nested-A"
        );
        // only_b không bị xóa (mode UpdateAToB)
        assert_eq!(
            fs::read_to_string(folder_b.join("only_b.txt")).unwrap(),
            "keep-me-on-B"
        );
        // A không bị đụng
        assert_eq!(
            fs::read_to_string(folder_a.join("only_a.txt")).unwrap(),
            "only-from-A"
        );

        let report = format!(
            "SMOKE E2E OK\nroot={}\nactions={}\nbytes={}\nB/only_a.txt=ok\nB/shared.txt=ok\nB/sub/nested.txt=ok\nB/only_b.txt=kept\n",
            root.display(),
            items.len(),
            bytes
        );
        fs::write(root.join("SMOKE_RESULT.txt"), &report).unwrap();
        println!("{report}");
    }

    /// Smoke KeepBoth: hai file khác nhau cùng path → sau sync cả hai nội dung còn.
    #[test]
    fn smoke_e2e_keep_both_real_folders() {
        let root = smoke_root();
        let folder_a = root.join("A");
        let folder_b = root.join("B");
        fs::create_dir_all(&folder_a).unwrap();
        fs::create_dir_all(&folder_b).unwrap();
        write_file(&folder_a.join("doc.txt"), b"content-A", false);
        write_file(&folder_b.join("doc.txt"), b"content-B", false);

        let item = PlanItem {
            id: "kb1".into(),
            plan_id: "p".into(),
            relative_path: "doc.txt".into(),
            comparison_key: "doc.txt".into(),
            action: ActionKind::KeepBoth,
            reason: "conflict_keep_both".into(),
            source_side: Some(ScanSide::A),
            destination_side: Some(ScanSide::B),
            source_size: Some(9),
            destination_size: Some(9),
            source_modified_ns: None,
            destination_modified_ns: None,
            source_hash: None,
            destination_hash: None,
            selected: true,
            risk_level: "high".into(),
            sequence_no: 1,
        };
        let cancel = AtomicBool::new(false);
        let mut sink = |_p: SafePoint<'_>| {};
        execute_action(
            &item,
            folder_a.to_str().unwrap(),
            folder_b.to_str().unwrap(),
            VerifyPolicy::Size,
            &cancel,
            &mut sink,
        )
        .expect("keep_both");

        assert_eq!(
            fs::read_to_string(folder_a.join("doc.txt")).unwrap(),
            "content-A"
        );
        assert_eq!(
            fs::read_to_string(folder_b.join("doc.txt")).unwrap(),
            "content-A"
        );
        let alt_on_a = fs::read_dir(&folder_a)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .find(|n| n.contains("conflict-from-B"))
            .expect("conflict file on A");
        assert_eq!(
            fs::read_to_string(folder_a.join(&alt_on_a)).unwrap(),
            "content-B"
        );
        fs::write(
            root.join("SMOKE_RESULT.txt"),
            format!(
                "SMOKE KeepBoth OK\nroot={}\nalt={alt_on_a}\n",
                root.display()
            ),
        )
        .unwrap();
        println!("KeepBoth OK root={} alt={}", root.display(), alt_on_a);
    }
}

//! Chuyển file vào Recycle Bin của Windows (GĐ7).
//!
//! Theo 07-Safety §11 và 09-Windows §10: Recycle Bin KHÔNG thay thế backup nội
//! bộ và journal. Ở đây nó chỉ được dùng như "cơ hội cuối" khi dọn (prune) các
//! bản sao lưu nội bộ đã hết hạn — thay vì xóa cứng, ta cố đẩy vào Recycle Bin
//! để người dùng còn khả năng phục hồi. Nếu thất bại, caller sẽ fallback xóa cứng.

#[cfg(windows)]
use std::path::Path;

/// Đẩy một file/thư mục vào Recycle Bin. Trả về `Ok(())` nếu thành công.
///
/// Best-effort: caller nên fallback sang xóa cứng nếu hàm này trả về `Err`.
#[cfg(windows)]
pub fn move_to_recycle_bin(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{
        SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
        FO_DELETE, SHFILEOPSTRUCTW,
    };

    if !path.exists() {
        return Ok(());
    }

    // pFrom yêu cầu chuỗi wide kết thúc bằng NULL kép (double null-terminated).
    let mut from: Vec<u16> = path.as_os_str().encode_wide().collect();
    from.push(0);
    from.push(0);

    // FOF flags là u16 trong struct; ép kiểu cho khớp.
    let flags: u16 =
        (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI) as u16;

    let mut op = SHFILEOPSTRUCTW {
        hwnd: 0,
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: flags,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };

    // SAFETY: `op` và buffer `from` sống suốt lời gọi; các con trỏ hợp lệ.
    let rc = unsafe { SHFileOperationW(&mut op) };
    if rc == 0 && op.fAnyOperationsAborted == 0 {
        Ok(())
    } else {
        Err(format!("SHFileOperationW thất bại (mã {rc})"))
    }
}

/// Nền tảng không phải Windows: chưa hỗ trợ Recycle Bin.
#[cfg(not(windows))]
pub fn move_to_recycle_bin(_path: &std::path::Path) -> Result<(), String> {
    Err("recycle bin chỉ hỗ trợ trên Windows".to_string())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn move_missing_file_is_ok() {
        let p = std::env::temp_dir().join("foldersync_recycle_missing_xyz.tmp");
        let _ = std::fs::remove_file(&p);
        assert!(move_to_recycle_bin(&p).is_ok());
    }

    #[test]
    fn move_existing_file_to_recycle_removes_it() {
        let dir = std::env::temp_dir();
        let p = dir.join(format!("foldersync_recycle_{}.tmp", uuid::Uuid::new_v4()));
        {
            let mut f = std::fs::File::create(&p).unwrap();
            f.write_all(b"trash me").unwrap();
        }
        assert!(p.exists());
        let r = move_to_recycle_bin(&p);
        assert!(r.is_ok(), "move_to_recycle_bin lỗi: {r:?}");
        assert!(!p.exists(), "file phải biến mất khỏi vị trí gốc");
    }
}

use crate::domain::error::AppError;
use std::path::{Path, PathBuf};

/// Kiểm tra hai thư mục có nằm lồng nhau không (02-User-Flows §1).
pub fn are_nested(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

/// Trả về true nếu path tồn tại.
#[allow(dead_code)]
pub fn exists(path: &Path) -> bool {
    path.exists()
}

/// Kiểm tra đủ quyền đọc cho thư mục. Ghi sẽ kiểm tra riêng khi cần.
pub fn can_read(path: &Path) -> bool {
    std::fs::read_dir(path).is_ok()
}

/// Kiểm tra đủ quyền ghi: thử tạo+tạo file ẩn tạm rồi xóa.
pub fn can_write(path: &Path) -> bool {
    let probe = path.join(".foldersync_write_probe");
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Serial ổ đĩa (volume) phục vụ drive binding (04-Data-Model §13).
/// Trên Windows dùng GetVolumeInformationW. Trả về None nếu không xác định được.
#[cfg(windows)]
pub fn volume_serial(path: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    let path_wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut serial: u32 = 0;
    let ret = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW(
            path_wide.as_ptr(),
            std::ptr::null_mut(),
            0,
            &mut serial,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0,
        )
    };
    if ret == 0 {
        None
    } else {
        Some(format!("{:08X}", serial))
    }
}

#[cfg(not(windows))]
pub fn volume_serial(_path: &Path) -> Option<String> {
    None
}

/// Thông tin nhận dạng volume phục vụ drive binding (04-Data-Model §13,
/// 09-Windows §11). Dùng để nhận diện USB dù ký tự ổ đĩa thay đổi.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct VolumeInfo {
    pub serial: Option<String>,
    pub label: Option<String>,
    pub filesystem: Option<String>,
    /// Ký tự ổ đĩa hiện thời, ví dụ "E:".
    pub drive_letter: Option<String>,
    /// Điểm gắn kết (mount point / volume root), ví dụ "E:\\".
    pub root: Option<String>,
}

/// Truy vấn thông tin volume chứa `path` trên Windows (GetVolumePathNameW +
/// GetVolumeInformationW). Trả về None nếu không xác định được.
#[cfg(windows)]
pub fn volume_info(path: &Path) -> Option<VolumeInfo> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetVolumeInformationW, GetVolumePathNameW};

    let path_wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    // Bước 1: tìm mount point (volume root) của path.
    let mut root_buf = [0u16; 260];
    let ok = unsafe {
        GetVolumePathNameW(
            path_wide.as_ptr(),
            root_buf.as_mut_ptr(),
            root_buf.len() as u32,
        )
    };
    if ok == 0 {
        return None;
    }
    let root = wide_to_string(&root_buf);

    // Bước 2: lấy label, serial, tên filesystem của volume root.
    let root_wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
    let mut label_buf = [0u16; 260];
    let mut fs_buf = [0u16; 260];
    let mut serial: u32 = 0;
    let got = unsafe {
        GetVolumeInformationW(
            root_wide.as_ptr(),
            label_buf.as_mut_ptr(),
            label_buf.len() as u32,
            &mut serial,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            fs_buf.as_mut_ptr(),
            fs_buf.len() as u32,
        )
    };

    let label = wide_to_string(&label_buf);
    let filesystem = wide_to_string(&fs_buf);
    let drive_letter = drive_letter_from_root(&root);

    Some(VolumeInfo {
        serial: if got != 0 {
            Some(format!("{:08X}", serial))
        } else {
            None
        },
        label: if label.is_empty() { None } else { Some(label) },
        filesystem: if filesystem.is_empty() {
            None
        } else {
            Some(filesystem)
        },
        drive_letter,
        root: if root.is_empty() { None } else { Some(root) },
    })
}

#[cfg(not(windows))]
pub fn volume_info(_path: &Path) -> Option<VolumeInfo> {
    None
}

/// Liệt kê các volume đang sẵn sàng (đã gắn) trên máy, phục vụ phát hiện USB
/// (09-Windows §11). Trên Windows duyệt các ký tự ổ đĩa A:..Z:.
#[cfg(windows)]
pub fn list_volumes() -> Vec<VolumeInfo> {
    let mut out = Vec::new();
    for c in b'A'..=b'Z' {
        let root = format!("{}:\\", c as char);
        let p = Path::new(&root);
        if p.exists() {
            if let Some(info) = volume_info(p) {
                out.push(info);
            }
        }
    }
    out
}

#[cfg(not(windows))]
pub fn list_volumes() -> Vec<VolumeInfo> {
    Vec::new()
}

/// Chuyển buffer wide (kết thúc NULL) thành String, bỏ phần đuôi NULL.
#[cfg(windows)]
fn wide_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Trích ký tự ổ đĩa "X:" từ root "X:\\".
#[cfg(windows)]
fn drive_letter_from_root(root: &str) -> Option<String> {
    let bytes = root.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        Some(root[..2].to_uppercase())
    } else {
        None
    }
}

/// Dung lượng trống (byte) khả dụng trên volume chứa `path`, phục vụ kiểm tra
/// trước khi đồng bộ (07-Safety §9). None nếu không xác định được.
#[cfg(windows)]
pub fn free_space(path: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let path_wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut free_avail: u64 = 0;
    let ret = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            path_wide.as_ptr(),
            &mut free_avail,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ret == 0 {
        None
    } else {
        Some(free_avail)
    }
}

#[cfg(not(windows))]
pub fn free_space(_path: &Path) -> Option<u64> {
    None
}

/// Kết quả validate hai thư mục cho một profile.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PathValidation {
    pub a_exists: bool,
    pub b_exists: bool,
    pub nested: bool,
    pub a_readable: bool,
    pub b_readable: bool,
    pub a_writable: bool,
    pub b_writable: bool,
    pub a_volume: Option<String>,
    pub b_volume: Option<String>,
}

/// Thực hiện toàn bộ pipeline validate (02-User-Flows §1).
pub fn validate_paths(a: &Path, b: &Path) -> Result<PathValidation, AppError> {
    if !a.exists() || !b.exists() {
        return Ok(PathValidation {
            a_exists: a.exists(),
            b_exists: b.exists(),
            nested: are_nested(a, b),
            a_readable: a.exists() && can_read(a),
            b_readable: b.exists() && can_read(b),
            a_writable: false,
            b_writable: false,
            a_volume: if a.exists() { volume_serial(a) } else { None },
            b_volume: if b.exists() { volume_serial(b) } else { None },
        });
    }

    let validation = PathValidation {
        a_exists: true,
        b_exists: true,
        nested: are_nested(a, b),
        a_readable: can_read(a),
        b_readable: can_read(b),
        a_writable: can_write(a),
        b_writable: can_write(b),
        a_volume: volume_serial(a),
        b_volume: volume_serial(b),
    };

    if validation.nested {
        return Err(AppError::NestedFolders);
    }
    if !validation.a_readable || !validation.b_readable {
        return Err(AppError::PermissionDenied(
            "không đủ quyền đọc một trong hai thư mục".into(),
        ));
    }
    if !validation.a_writable || !validation.b_writable {
        return Err(AppError::PermissionDenied(
            "không đủ quyền ghi một trong hai thư mục".into(),
        ));
    }
    Ok(validation)
}

/// Chuẩn hóa một đường dẫn thành absolute, canonical nếu có thể.
#[allow(dead_code)]
pub fn canonicalize_or_raw(p: &str) -> PathBuf {
    let p = PathBuf::from(p);
    p.canonicalize().unwrap_or(p)
}

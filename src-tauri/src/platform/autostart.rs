//! Chạy cùng Windows (Run on startup) qua Registry Run key (GĐ9, 09-Windows §12).
//!
//! Ghi/xóa giá trị tại HKCU\Software\Microsoft\Windows\CurrentVersion\Run.
//! Dùng windows-sys sẵn có, không thêm crate ngoài.

/// Tên giá trị trong Run key.
#[cfg(windows)]
const RUN_VALUE_NAME: &str = "FolderSyncDesktop";
#[cfg(windows)]
const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// Bật/tắt chạy cùng Windows. Khi bật, ghi đường dẫn executable hiện tại.
#[cfg(windows)]
pub fn set_autostart(enable: bool) -> Result<(), String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };

    let subkey: Vec<u16> = to_wide(RUN_KEY_PATH);
    let value_name: Vec<u16> = to_wide(RUN_VALUE_NAME);

    let mut hkey: windows_sys::Win32::System::Registry::HKEY = 0;
    let rc = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(format!("không mở được Run key (mã {rc})"));
    }

    let result = if enable {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        // Bọc trong dấu ngoặc kép để an toàn với đường dẫn có khoảng trắng.
        let quoted = format!("\"{}\"", exe.to_string_lossy());
        let data: Vec<u16> = quoted.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = std::mem::size_of_val(&data[..]) as u32;
        let set = unsafe {
            RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                bytes,
            )
        };
        if set == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("không ghi được giá trị autostart (mã {set})"))
        }
    } else {
        let del = unsafe { RegDeleteValueW(hkey, value_name.as_ptr()) };
        // Không tồn tại cũng coi như thành công.
        if del == ERROR_SUCCESS || del == 2 {
            Ok(())
        } else {
            Err(format!("không xóa được giá trị autostart (mã {del})"))
        }
    };

    unsafe { RegCloseKey(hkey) };
    result
}

/// Kiểm tra autostart đang bật hay không (giá trị có tồn tại trong Run key).
#[cfg(windows)]
pub fn is_autostart_enabled() -> bool {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
    };

    let subkey: Vec<u16> = to_wide(RUN_KEY_PATH);
    let value_name: Vec<u16> = to_wide(RUN_VALUE_NAME);

    let mut hkey: windows_sys::Win32::System::Registry::HKEY = 0;
    let rc = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_QUERY_VALUE,
            &mut hkey,
        )
    };
    if rc != ERROR_SUCCESS {
        return false;
    }
    let query = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    unsafe { RegCloseKey(hkey) };
    query == ERROR_SUCCESS
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(not(windows))]
pub fn set_autostart(_enable: bool) -> Result<(), String> {
    Err("autostart chỉ hỗ trợ trên Windows".to_string())
}

#[cfg(not(windows))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn autostart_toggle_roundtrip() {
        // Bật rồi kiểm tra, tắt rồi kiểm tra. Ghi vào HKCU của user chạy test.
        set_autostart(true).unwrap();
        assert!(is_autostart_enabled());
        set_autostart(false).unwrap();
        assert!(!is_autostart_enabled());
    }
}

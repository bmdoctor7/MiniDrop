#[cfg(target_os = "windows")]
mod imp {
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyW, RegDeleteKeyW, RegDeleteValueW, RegOpenKeyExW,
        RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
    };

    const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE_NAME: &str = "MiniDrop";
    const LEGACY_VALUE_NAME: &str = "LanDrop";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn set_reg_sz_at(subkey: &str, name: &str, value: &str) -> Result<(), String> {
        let subkey_w = to_wide(subkey);
        let name_w = to_wide(name);
        let val_w = to_wide(value);
        let mut hkey: HKEY = null_mut();

        let status = unsafe { RegCreateKeyW(HKEY_CURRENT_USER, subkey_w.as_ptr(), &mut hkey) };
        if status != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyW failed with code {status}"));
        }

        let byte_len = (val_w.len() * std::mem::size_of::<u16>()) as u32;
        let set_status = unsafe {
            RegSetValueExW(
                hkey,
                name_w.as_ptr(),
                0,
                REG_SZ,
                val_w.as_ptr() as *const u8,
                byte_len,
            )
        };
        unsafe { RegCloseKey(hkey) };

        if set_status != ERROR_SUCCESS {
            return Err(format!("RegSetValueExW failed with code {set_status}"));
        }
        Ok(())
    }

    pub fn get_reg_sz_at(subkey: &str, name: &str) -> Option<String> {
        let subkey_w = to_wide(subkey);
        let name_w = to_wide(name);
        let mut hkey: HKEY = null_mut();

        let open_status = unsafe {
            RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey)
        };
        if open_status != ERROR_SUCCESS {
            return None;
        }

        let mut val_type: u32 = 0;
        let mut byte_len: u32 = 0;
        let query_len_status = unsafe {
            RegQueryValueExW(
                hkey,
                name_w.as_ptr(),
                null_mut(),
                &mut val_type,
                null_mut(),
                &mut byte_len,
            )
        };
        if query_len_status != ERROR_SUCCESS || val_type != REG_SZ || byte_len == 0 {
            unsafe { RegCloseKey(hkey) };
            return None;
        }

        let u16_len = (byte_len as usize).div_ceil(2);
        let mut buf = vec![0u16; u16_len];
        let query_status = unsafe {
            RegQueryValueExW(
                hkey,
                name_w.as_ptr(),
                null_mut(),
                &mut val_type,
                buf.as_mut_ptr() as *mut u8,
                &mut byte_len,
            )
        };
        unsafe { RegCloseKey(hkey) };

        if query_status != ERROR_SUCCESS {
            return None;
        }

        let actual_u16 = (byte_len as usize) / 2;
        buf.truncate(actual_u16);
        while buf.last() == Some(&0) {
            buf.pop();
        }
        Some(String::from_utf16_lossy(&buf))
    }

    pub fn delete_reg_value_at(subkey: &str, name: &str) -> Result<(), String> {
        let subkey_w = to_wide(subkey);
        let name_w = to_wide(name);
        let mut hkey: HKEY = null_mut();

        let open_status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey_w.as_ptr(),
                0,
                KEY_WRITE,
                &mut hkey,
            )
        };
        if open_status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if open_status != ERROR_SUCCESS {
            return Err(format!("RegOpenKeyExW failed with code {open_status}"));
        }

        let del_status = unsafe { RegDeleteValueW(hkey, name_w.as_ptr()) };
        unsafe { RegCloseKey(hkey) };

        if del_status == ERROR_SUCCESS || del_status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("RegDeleteValueW failed with code {del_status}"))
        }
    }

    pub fn delete_reg_key_at(subkey: &str) -> Result<(), String> {
        let subkey_w = to_wide(subkey);
        let status = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, subkey_w.as_ptr()) };
        if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!("RegDeleteKeyW failed with code {status}"))
        }
    }

    pub fn is_autostart_enabled() -> bool {
        get_reg_sz_at(RUN_SUBKEY, VALUE_NAME)
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
    }

    pub fn set_autostart_enabled(enabled: bool) -> Result<(), String> {
        let _ = delete_reg_value_at(RUN_SUBKEY, LEGACY_VALUE_NAME);
        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Failed to locate current exe: {e}"))?;
            let cmd = format!("\"{}\" --minimized", exe.display());
            set_reg_sz_at(RUN_SUBKEY, VALUE_NAME, &cmd)
        } else {
            delete_reg_value_at(RUN_SUBKEY, VALUE_NAME)
        }
    }
}

#[cfg(target_os = "windows")]
pub use imp::{
    delete_reg_key_at, delete_reg_value_at, get_reg_sz_at, is_autostart_enabled,
    set_autostart_enabled, set_reg_sz_at,
};

#[cfg(not(target_os = "windows"))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(not(target_os = "windows"))]
pub fn set_autostart_enabled(_enabled: bool) -> Result<(), String> {
    Ok(())
}

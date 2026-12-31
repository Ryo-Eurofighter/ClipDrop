#[cfg(windows)]
mod imp {
    use winreg::enums::*;
    use winreg::RegKey;

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const APP_NAME: &str = "ClipDrop";

    pub fn set_autostart(enabled: bool) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(RUN_KEY)
            .map_err(|e| format!("Registry open failed: {e}"))?;

        if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Cannot resolve executable path: {e}"))?;
            let value = format!("\"{}\" --minimized", exe.to_string_lossy());
            key.set_value(APP_NAME, &value)
                .map_err(|e| format!("Registry write failed: {e}"))?;
        } else {
            let _ = key.delete_value(APP_NAME);
        }
        Ok(())
    }

    pub fn is_autostart_enabled() -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        hkcu.open_subkey(RUN_KEY)
            .ok()
            .and_then(|key| key.get_value::<String, _>(APP_NAME).ok())
            .is_some()
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn set_autostart(_enabled: bool) -> Result<(), String> {
        Ok(())
    }

    pub fn is_autostart_enabled() -> bool {
        false
    }
}

pub use imp::{is_autostart_enabled, set_autostart};

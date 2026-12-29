//! Autostart via `tauri-plugin-autostart` (HKCU Run key under the hood).
#![deny(warnings)]

use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

pub fn set(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let m = app.autolaunch();
    if enabled {
        m.enable().map_err(|e| format!("autostart enable: {e}"))
    } else {
        m.disable().map_err(|e| format!("autostart disable: {e}"))
    }
}

pub fn is_enabled(app: &AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

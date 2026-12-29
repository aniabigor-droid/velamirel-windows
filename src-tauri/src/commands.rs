//! Typed `invoke()` surface for the React frontend.
#![deny(warnings)]

use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::{AppHandle, State};

use crate::{core, proxy, wfp};

pub struct UiPrefs {
    pub close_to_tray: AtomicBool,
    pub ks_requested: AtomicBool,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            close_to_tray: AtomicBool::new(true),
            ks_requested: AtomicBool::new(false),
        }
    }
}

#[derive(Serialize)]
pub struct OpResult {
    pub rc: i32,
    pub message: String,
}

fn op(rc: i32) -> OpResult {
    OpResult { rc, message: core::rc_message(rc).into() }
}

fn status_json() -> Result<serde_json::Value, String> {
    let s = core::with(|c| unsafe { core::take_json((c.get_status)(), c.free_string) })?;
    serde_json::from_str(&s).map_err(|e| format!("core status is not JSON: {e}"))
}

#[tauri::command]
pub fn start_mode(mode: String, system_proxy: bool) -> Result<OpResult, String> {
    let rc = core::with(|c| {
        let m = core::cstring(&mode)?;
        Ok::<i32, String>(unsafe { (c.start_mode)(m.as_ptr()) })
    })??;
    if rc == 0 && system_proxy && mode == "dpi" {
        let v = status_json()?;
        let port = v["dpiPort"].as_u64().unwrap_or(0) as u16;
        proxy::enable_system_proxy("127.0.0.1", port)?;
    }
    Ok(op(rc))
}

#[tauri::command]
pub fn stop() -> Result<OpResult, String> {
    let _ = proxy::disable_system_proxy();
    if wfp::is_active() {
        wfp::disable_kill_switch();
    }
    Ok(op(core::with(|c| unsafe { (c.stop)() })?))
}

#[tauri::command]
pub fn get_status() -> Result<String, String> {
    core::with(|c| unsafe { core::take_json((c.get_status)(), c.free_string) })
}

#[tauri::command]
pub fn test_network() -> Result<OpResult, String> {
    Ok(op(core::with(|c| unsafe { (c.test_network)() })?))
}

#[tauri::command]
pub fn import_conf(path: String, kind: String) -> Result<OpResult, String> {
    let rc = core::with(|c| {
        let p = core::cstring(&path)?;
        let k = core::cstring(&kind)?;
        Ok::<i32, String>(unsafe { (c.import_conf)(p.as_ptr(), k.as_ptr()) })
    })??;
    Ok(op(rc))
}

#[tauri::command]
pub fn set_dns_mode(mode: String) -> Result<OpResult, String> {
    let rc = core::with(|c| {
        let m = core::cstring(&mode)?;
        Ok::<i32, String>(unsafe { (c.set_dns_mode)(m.as_ptr()) })
    })??;
    Ok(op(rc))
}

#[tauri::command]
pub fn get_logs() -> Result<String, String> {
    core::with(|c| unsafe { core::take_json((c.get_logs)(), c.free_string) })
}

#[tauri::command]
pub fn export_logs() -> Result<String, String> {
    let logs = get_logs()?;
    let dir = dirs::download_dir().ok_or("Downloads folder not found")?;
    let path = dir.join("velamirel-logs.json");
    std::fs::write(&path, logs).map_err(|e| format!("write logs: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn set_kill_switch(enabled: bool, prefs: State<'_, UiPrefs>) -> Result<String, String> {
    prefs.ks_requested.store(enabled, Ordering::SeqCst);
    if enabled {
        let v = status_json()?;
        let luid = v["wintunLuid"].as_u64().unwrap_or(0);
        wfp::enable_kill_switch(luid).map_err(|rc| {
            if rc == wfp::ERROR_ACCESS_DENIED {
                "elevation_required".to_string()
            } else {
                format!("wfp_error_{rc}")
            }
        })?;
        Ok("active".into())
    } else {
        wfp::disable_kill_switch();
        Ok("inactive".into())
    }
}

#[tauri::command]
pub fn set_system_proxy(enabled: bool) -> Result<String, String> {
    if enabled {
        let v = status_json()?;
        let port = v["dpiPort"].as_u64().unwrap_or(0) as u16;
        proxy::enable_system_proxy("127.0.0.1", port)?;
    } else {
        proxy::disable_system_proxy()?;
    }
    Ok(if proxy::is_enabled() { "on" } else { "off" }.into())
}

#[tauri::command]
pub fn set_close_to_tray(enabled: bool, prefs: State<'_, UiPrefs>) -> Result<bool, String> {
    prefs.close_to_tray.store(enabled, Ordering::SeqCst);
    Ok(enabled)
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    crate::autostart::set(&app, enabled)?;
    Ok(enabled)
}

#[tauri::command]
pub fn get_autostart(app: AppHandle) -> Result<bool, String> {
    Ok(crate::autostart::is_enabled(&app))
}

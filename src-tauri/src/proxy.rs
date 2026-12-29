//! Windows system proxy: `HKCU\...\Internet Settings` + mandatory WinINET refresh.
//!
//! A snapshot of the previous values is stored so disabling restores exactly what
//! the user had (not a hardcoded "off"). Tunnel modes do not use the system proxy.
#![deny(warnings)]
#![allow(clippy::unnecessary_cast)]

use windows_sys::Win32::Networking::WinInet::{
    InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
};
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE};
use winreg::RegKey;

const INET: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
const PREV_SERVER: &str = "VelaPrevProxyServer";
const PREV_ENABLE: &str = "VelaPrevProxyEnable";
const PREV_OVERRIDE: &str = "VelaPrevProxyOverride";

fn hkcu() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}

/// Without both notifications WinINET keeps the old settings until logoff.
fn refresh() {
    unsafe {
        InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            std::ptr::null_mut(),
            0,
        );
        InternetSetOptionW(
            std::ptr::null_mut(),
            INTERNET_OPTION_REFRESH,
            std::ptr::null_mut(),
            0,
        );
    }
}

fn snapshot(key: &RegKey) -> (String, u32, String) {
    (
        key.get_value("ProxyServer").unwrap_or_default(),
        key.get_value("ProxyEnable").unwrap_or(0u32),
        key.get_value("ProxyOverride").unwrap_or_default(),
    )
}

pub fn enable_system_proxy(host: &str, port: u16) -> Result<(), String> {
    if port == 0 {
        return Err("DPI proxy port is 0; start DPI mode first".into());
    }
    if host.trim().is_empty() {
        return Err("proxy host must not be empty".into());
    }
    let key = hkcu()
        .create_subkey(INET)
        .map_err(|e| format!("open Internet Settings: {e}"))?
        .0;
    let (srv, en, ovr) = snapshot(&key);
    key.set_value(PREV_SERVER, &srv).map_err(|e| e.to_string())?;
    key.set_value(PREV_ENABLE, &en).map_err(|e| e.to_string())?;
    key.set_value(PREV_OVERRIDE, &ovr).map_err(|e| e.to_string())?;
    key.set_value("ProxyEnable", &1u32).map_err(|e| e.to_string())?;
    key.set_value("ProxyServer", &format!("{host}:{port}"))
        .map_err(|e| e.to_string())?;
    key.set_value("ProxyOverride", &"<local>")
        .map_err(|e| e.to_string())?;
    refresh();
    Ok(())
}

pub fn disable_system_proxy() -> Result<(), String> {
    let key = hkcu()
        .open_subkey_with_flags(INET, KEY_READ | KEY_SET_VALUE)
        .map_err(|e| format!("open Internet Settings: {e}"))?;
    // No snapshot => we never enabled it; leave the user's settings alone.
    if key.get_value::<u32, _>(PREV_ENABLE).is_err() {
        return Ok(());
    }
    let srv: String = key.get_value(PREV_SERVER).unwrap_or_default();
    let en: u32 = key.get_value(PREV_ENABLE).unwrap_or(0);
    let ovr: String = key.get_value(PREV_OVERRIDE).unwrap_or_default();
    key.set_value("ProxyEnable", &en).map_err(|e| e.to_string())?;
    key.set_value("ProxyServer", &srv).map_err(|e| e.to_string())?;
    key.set_value("ProxyOverride", &ovr).map_err(|e| e.to_string())?;
    let _ = key.delete_value(PREV_SERVER);
    let _ = key.delete_value(PREV_ENABLE);
    let _ = key.delete_value(PREV_OVERRIDE);
    refresh();
    Ok(())
}

pub fn is_enabled() -> bool {
    hkcu()
        .open_subkey_with_flags(INET, KEY_READ)
        .map(|k| k.get_value::<u32, _>("ProxyEnable").unwrap_or(0) == 1)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Single test mutates the registry: enable -> verify -> disable -> exact restore.
    #[test]
    fn toggle_writes_registry_and_restores_snapshot() {
        let before = {
            let k = hkcu().create_subkey(INET).unwrap().0;
            snapshot(&k)
        };

        enable_system_proxy("127.0.0.1", 10808).expect("enable proxy");
        {
            let k = hkcu().open_subkey_with_flags(INET, KEY_READ).unwrap();
            assert_eq!(k.get_value::<u32, _>("ProxyEnable").unwrap(), 1);
            assert_eq!(
                k.get_value::<String, _>("ProxyServer").unwrap(),
                "127.0.0.1:10808"
            );
            assert_eq!(k.get_value::<String, _>("ProxyOverride").unwrap(), "<local>");
        }
        assert!(is_enabled());

        disable_system_proxy().expect("disable proxy");
        let after = {
            let k = hkcu().open_subkey_with_flags(INET, KEY_READ).unwrap();
            snapshot(&k)
        };
        assert_eq!(after, before, "previous user settings must be restored exactly");
    }

    #[test]
    fn rejects_invalid_arguments_without_touching_registry() {
        assert!(enable_system_proxy("127.0.0.1", 0).is_err());
        assert!(enable_system_proxy("   ", 1080).is_err());
    }
}

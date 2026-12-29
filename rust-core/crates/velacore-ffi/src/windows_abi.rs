//! C ABI boundary for the Windows host (replaces the JNI surface).
//! Every export is panic-safe (`catch_unwind`); strings are heap-allocated UTF-8
//! and must be released with `vela_free_string`.
#![deny(warnings)]
#![allow(clippy::unnecessary_cast)]

use std::collections::VecDeque;
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};

static LOG_RING: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static STATE: Mutex<Option<RunningMode>> = Mutex::new(None);

struct RunningMode {
    mode: String,
    dpi_port: u16,
    wintun: Option<Arc<vela_tun::windows::WintunTun>>,
}

fn ring_log(level: i32, msg: &str) {
    if let Ok(mut q) = LOG_RING.lock() {
        if q.len() >= 2000 {
            q.pop_front();
        }
        q.push_back(format!("[{level}] {msg}"));
    }
}

/// Registered into vela-dpi / vela-awg; SOCKET round-trips through i32 (Win64
/// socket handles are 32-bit values), zero-extended back to usize.
fn win_protect(fd: i32) -> bool {
    vela_dpi::sys::windows::protect_socket_if_needed((fd as u32) as usize)
}

fn cstr(s: *const c_char) -> String {
    if s.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned()
}

fn out_json(s: String) -> *mut c_char {
    CString::new(s)
        .map(|c| c.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub extern "C" fn vela_init() -> i32 {
    catch_unwind(|| {
        vela_dpi::set_socket_protector(Some(win_protect));
        vela_awg::set_socket_protector(Some(win_protect));
        vela_dpi::sys::set_log_sink(Some(ring_log));
        vela_awg::set_log_sink(Some(ring_log));
        0
    })
    .unwrap_or(-2)
}

/// mode: "dpi" | "hybrid" | "warp_awg" | "warp_masque".
/// 0 = OK; -1 engine error; -2 bad mode/panic; -3 already running;
/// -4 elevation required (Wintun); -5 MASQUE crate pending (explicit, documented).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vela_start_mode(mode: *const c_char) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let mode = cstr(mode);
        let mut st = STATE.lock().unwrap();
        if st.is_some() {
            return -3;
        }
        match mode.as_str() {
            "dpi" => {
                match super::dpi_controller().start(
                    "127.0.0.1",
                    0,
                    vela_dpi::DpiProfilePreset::AutoBalanced,
                    false,
                ) {
                    Ok(port) => {
                        *st = Some(RunningMode { mode, dpi_port: port, wintun: None });
                        0
                    }
                    Err(_) => -1,
                }
            }
            "hybrid" | "warp_awg" => {
                let tun = match vela_tun::windows::WintunTun::create("VelaMirel") {
                    Ok(t) => Arc::new(t),
                    Err(e) => {
                        ring_log(2, &format!("wintun create: {e}"));
                        return -4;
                    }
                };
                let cfg = vela_tun::TunRouterConfig::default();
                if super::tun_controller().start_on_wintun(Arc::clone(&tun), cfg).is_err() {
                    return -1;
                }
                *st = Some(RunningMode { mode, dpi_port: 0, wintun: Some(tun) });
                0
            }
            "warp_masque" => -5,
            _ => -2,
        }
    }))
    .unwrap_or(-2)
}

#[unsafe(no_mangle)]
pub extern "C" fn vela_stop() -> i32 {
    catch_unwind(|| {
        if let Some(ctrl) = super::DPI_CONTROLLER.get() {
            ctrl.stop();
        }
        if let Some(ctrl) = super::TUN_CONTROLLER.get() {
            ctrl.stop();
        }
        STATE.lock().unwrap().take(); // dropping the Arc closes the Wintun adapter
        0
    })
    .unwrap_or(-2)
}

#[unsafe(no_mangle)]
pub extern "C" fn vela_get_status() -> *mut c_char {
    catch_unwind(|| {
        let st = STATE.lock().unwrap();
        let core = super::build_core_info_json();
        let dpi = super::dpi_controller().snapshot_telemetry_json();
        let tun = super::tun_controller().snapshot_telemetry_json();
        let (mode, port) = st
            .as_ref()
            .map(|s| (s.mode.as_str(), s.dpi_port))
            .unwrap_or(("off", 0));
        let luid = st.as_ref().and_then(|s| s.wintun.as_ref()).map(|t| t.luid).unwrap_or(0);
        out_json(format!(
            "{{\"mode\":\"{mode}\",\"dpiPort\":{port},\"wintunLuid\":{luid},\"core\":{core},\"dpi\":{dpi},\"tun\":{tun}}}"
        ))
    })
    .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vela_free_string(s: *mut c_char) {
    if !s.is_null() {
        drop(unsafe { CString::from_raw(s) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn vela_test_network() -> i32 {
    catch_unwind(|| {
        use std::net::{SocketAddr, TcpStream};
        use std::time::Duration;
        for a in ["1.1.1.1:443", "8.8.8.8:443"] {
            if let Ok(addr) = a.parse::<SocketAddr>() {
                if TcpStream::connect_timeout(&addr, Duration::from_secs(3)).is_ok() {
                    return 0;
                }
            }
        }
        -1
    })
    .unwrap_or(-2)
}

/// Maps an AmneziaWG .conf (INI) onto the core JSON schema consumed by
/// `apply_tun_warp_json` (keys verified against build_awg_config_from_json).
fn awg_conf_to_json(text: &str) -> Result<String, String> {
    use std::collections::BTreeMap;
    if !text.contains("[Interface]") || !text.contains("[Peer]") {
        return Err("missing [Interface]/[Peer] section".into());
    }
    let mut sec = String::new();
    let mut map: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with(';') {
            continue;
        }
        if l.starts_with('[') && l.ends_with(']') {
            sec = l[1..l.len() - 1].to_ascii_lowercase();
            map.entry(sec.clone()).or_default();
        } else if let Some((k, v)) = l.split_once('=') {
            if !sec.is_empty() {
                map.get_mut(&sec)
                    .unwrap()
                    .insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
            }
        }
    }
    let iface = map.get("interface").cloned().unwrap_or_default();
    let peer = map.get("peer").cloned().unwrap_or_default();
    let priv_b64 = iface.get("privatekey").ok_or("Interface.PrivateKey missing")?;
    vela_awg::decode_b64_key32(priv_b64).map_err(|_| "PrivateKey is not a 32-byte base64 key")?;
    let jc: u8 = iface.get("jc").and_then(|v| v.parse().ok()).unwrap_or(0);
    if jc > 16 {
        return Err("Jc must be <= 16".into());
    }
    fn push_str(fields: &mut Vec<String>, k: &str, v: &str) {
        fields.push(format!("\"{k}\":\"{}\"", super::escape_json_str(v)));
    }
    let mut fields: Vec<String> = Vec::new();
    push_str(&mut fields, "privateKey", priv_b64);
    if let Some(v) = peer.get("publickey") {
        push_str(&mut fields, "peerPublicKey", v);
    }
    if let Some(v) = iface.get("presharedkey").or_else(|| peer.get("presharedkey")) {
        push_str(&mut fields, "presharedKey", v);
    }
    if let Some(v) = peer.get("endpoint") {
        push_str(&mut fields, "customEndpoint", v);
        fields.push("\"strictCustomEndpoint\":true".to_string());
    }
    for addr in iface.get("address").map(|a| a.split(',')).into_iter().flatten() {
        let a = addr.trim();
        if a.contains(':') {
            push_str(&mut fields, "addressV6", a);
        } else if !a.is_empty() {
            push_str(&mut fields, "addressV4", a);
        }
    }
    for (k, json_key) in [
        ("jc", "jc"), ("jmin", "jmin"), ("jmax", "jmax"),
        ("s1", "s1"), ("s2", "s2"),
        ("h1", "h1"), ("h2", "h2"), ("h3", "h3"), ("h4", "h4"),
    ] {
        if let Some(v) = iface.get(k) {
            fields.push(format!("\"{json_key}\":{}", v.parse::<i64>().unwrap_or(0)));
        }
    }
    for i in 1..=5 {
        if let Some(v) = iface.get(&format!("i{i}")) {
            push_str(&mut fields, &format!("customI{i}"), v);
        }
    }
    Ok(format!("{{{}}}", fields.join(",")))
}

/// kind: "awg" | "masque". 0 = OK; -1 IO error; -2 validation error; -5 MASQUE pending.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vela_import_conf(path: *const c_char, kind: *const c_char) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let text = match std::fs::read_to_string(cstr(path)) {
            Ok(t) => t,
            Err(e) => {
                ring_log(2, &format!("import read: {e}"));
                return -1;
            }
        };
        match cstr(kind).as_str() {
            "awg" => match awg_conf_to_json(&text) {
                Ok(json) => super::apply_tun_warp_json(&json) as i32,
                Err(e) => {
                    ring_log(2, &format!("awg conf invalid: {e}"));
                    -2
                }
            },
            "masque" => -5,
            _ => -2,
        }
    }))
    .unwrap_or(-2)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn vela_set_dns_mode(mode: *const c_char) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        let mut cfg = vela_tun::TunRouterConfig::default();
        cfg.dns_config.doh_provider = cstr(mode);
        super::tun_controller().reload_config(cfg);
        0
    }))
    .unwrap_or(-2)
}

#[unsafe(no_mangle)]
pub extern "C" fn vela_get_logs() -> *mut c_char {
    catch_unwind(|| {
        let q = LOG_RING.lock().unwrap();
        let joined: Vec<String> = q
            .iter()
            .map(|l| format!("\"{}\"", super::escape_json_str(l)))
            .collect();
        out_json(format!("{{\"logs\":[{}]}}", joined.join(",")))
    })
    .unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_lifecycle_dpi_mode() {
        assert_eq!(vela_init(), 0);
        let mode = CString::new("dpi").unwrap();
        let rc = unsafe { vela_start_mode(mode.as_ptr()) };
        assert_eq!(rc, 0, "dpi mode must start without elevation");
        let status = vela_get_status();
        assert!(!status.is_null());
        let s = unsafe { CStr::from_ptr(status) }.to_string_lossy().into_owned();
        assert!(s.contains("\"mode\":\"dpi\""));
        assert!(s.contains("\"dpiPort\":"));
        unsafe { vela_free_string(status) };
        assert_eq!(vela_stop(), 0);
        let logs = vela_get_logs();
        assert!(!logs.is_null());
        unsafe { vela_free_string(logs) };
    }

    #[test]
    fn awg_conf_validation_rejects_garbage() {
        assert!(awg_conf_to_json("not a config").is_err());
        let good = "[Interface]\nPrivateKey = AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\nJc = 4\n[Peer]\nPublicKey = bmXOC+F1FxEMF9dyiK2H5/1SUtzH0JuVo51h2wPfgyo=\nEndpoint = 162.159.192.1:2408\nAllowedIPs = 0.0.0.0/0\n";
        let json = awg_conf_to_json(good).expect("valid conf");
        assert!(json.contains("\"privateKey\""));
        assert!(json.contains("\"jc\":4"));
        assert!(json.contains("\"customEndpoint\":\"162.159.192.1:2408\""));
    }
}

//! Typed loader for the core C ABI (`velacore.dll`, step 3.4).
#![deny(warnings)]

use std::ffi::{c_char, CStr, CString};
use std::sync::OnceLock;

use parking_lot::Mutex;

pub struct CoreApi {
    _lib: libloading::Library,
    pub init: unsafe extern "C" fn() -> i32,
    pub start_mode: unsafe extern "C" fn(*const c_char) -> i32,
    pub stop: unsafe extern "C" fn() -> i32,
    pub get_status: unsafe extern "C" fn() -> *mut c_char,
    pub free_string: unsafe extern "C" fn(*mut c_char),
    pub test_network: unsafe extern "C" fn() -> i32,
    pub import_conf: unsafe extern "C" fn(*const c_char, *const c_char) -> i32,
    pub set_dns_mode: unsafe extern "C" fn(*const c_char) -> i32,
    pub get_logs: unsafe extern "C" fn() -> *mut c_char,
}

static CORE: OnceLock<Mutex<Option<CoreApi>>> = OnceLock::new();

fn slot() -> &'static Mutex<Option<CoreApi>> {
    CORE.get_or_init(|| Mutex::new(None))
}

/// Loads the DLL and registers the Windows socket protector via `vela_init`.
pub fn load() -> Result<(), String> {
    let mut g = slot().lock();
    if g.is_some() {
        return Ok(());
    }
    unsafe {
        let lib = libloading::Library::new("velacore.dll")
            .map_err(|e| format!("velacore.dll not found next to the executable: {e}"))?;
        macro_rules! sym {
            ($n:literal) => {
                *lib.get::<_>(concat!($n, "\0").as_bytes())
                    .map_err(|e| format!("missing export {}: {e}", $n))?
            };
        }
        let api = CoreApi {
            init: sym!("vela_init"),
            start_mode: sym!("vela_start_mode"),
            stop: sym!("vela_stop"),
            get_status: sym!("vela_get_status"),
            free_string: sym!("vela_free_string"),
            test_network: sym!("vela_test_network"),
            import_conf: sym!("vela_import_conf"),
            set_dns_mode: sym!("vela_set_dns_mode"),
            get_logs: sym!("vela_get_logs"),
            _lib: lib,
        };
        let rc = (api.init)();
        if rc != 0 {
            return Err(format!("vela_init failed with rc={rc}"));
        }
        *g = Some(api);
    }
    Ok(())
}

pub fn with<R>(f: impl FnOnce(&CoreApi) -> R) -> Result<R, String> {
    let g = slot().lock();
    g.as_ref()
        .map(f)
        .ok_or_else(|| "core is not loaded".to_string())
}

/// Copies a core-allocated JSON string and releases it with the core allocator.
pub fn take_json(p: *mut c_char, free: unsafe extern "C" fn(*mut c_char)) -> String {
    if p.is_null() {
        return "{}".into();
    }
    unsafe {
        let s = CStr::from_ptr(p).to_string_lossy().into_owned();
        free(p);
        s
    }
}

pub fn cstring(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|_| "argument contains a NUL byte".to_string())
}

/// Stable ABI status keys; the UI localizes them.
pub fn rc_message(rc: i32) -> &'static str {
    match rc {
        0 => "ok",
        -1 => "engine_error",
        -2 => "invalid_argument",
        -3 => "already_running",
        -4 => "elevation_required",
        -5 => "masque_pending",
        _ => "unknown_error",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rc_codes_map_to_stable_keys() {
        assert_eq!(rc_message(0), "ok");
        assert_eq!(rc_message(-4), "elevation_required");
        assert_eq!(rc_message(-5), "masque_pending");
        assert_eq!(rc_message(-99), "unknown_error");
    }

    #[test]
    fn cstring_rejects_nul_and_take_json_handles_null() {
        assert!(cstring("dpi").is_ok());
        assert!(cstring("a\0b").is_err());
        unsafe extern "C" fn never_free(_p: *mut c_char) {
            panic!("free must not be called for a null pointer");
        }
        assert_eq!(take_json(std::ptr::null_mut(), never_free), "{}");
    }

    /// Full ABI round-trip through `libloading` (step 3.4 criterion).
    /// Requires `velacore.dll` on PATH — CI stages it before running.
    #[test]
    #[ignore = "requires velacore.dll on PATH"]
    fn abi_all_exports_round_trip() {
        load().expect("load velacore.dll");
        with(|c| unsafe {
            let mode = cstring("dpi").unwrap();
            assert_eq!((c.start_mode)(mode.as_ptr()), 0, "DPI must start without elevation");

            let status = take_json((c.get_status)(), c.free_string);
            assert!(status.contains("\"mode\":\"dpi\""), "status={status}");
            assert!(status.contains("dpiPort"), "status={status}");
            let v: serde_json::Value = serde_json::from_str(&status).expect("status is JSON");
            assert!(v["dpiPort"].as_u64().unwrap_or(0) > 0, "proxy port must be bound");

            // Already-running guard.
            assert_eq!((c.start_mode)(mode.as_ptr()), -3);

            let dns = cstring("cloudflare").unwrap();
            assert_eq!((c.set_dns_mode)(dns.as_ptr()), 0);

            let bad_path = cstring("Z:\\definitely\\missing.conf").unwrap();
            let kind = cstring("awg").unwrap();
            assert_eq!((c.import_conf)(bad_path.as_ptr(), kind.as_ptr()), -1);

            let masque = cstring("warp_masque").unwrap();
            assert_eq!((c.start_mode)(masque.as_ptr()), -3); // running => guard precedes mode

            let logs = take_json((c.get_logs)(), c.free_string);
            assert!(logs.contains("logs"), "logs={logs}");

            let _ = (c.test_network)(); // network may be restricted on CI; must not panic
            assert_eq!((c.stop)(), 0);
            let off = take_json((c.get_status)(), c.free_string);
            assert!(off.contains("\"mode\":\"off\""), "status after stop={off}");
        })
        .expect("core loaded");
    }
}

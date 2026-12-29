//! Windows Winsock2 + WFP analogue of the Android `protect_fd` / cellular tuning layer.
//!
//! Protect = `IP_UNICAST_IF` uplink bind (fail-closed) + a WFP permit keyed by the
//! socket's local port, installed in a DYNAMIC session so filters vanish when the
//! process dies (crash-safe). See docs/architecture.md ADR-02.
#![deny(warnings)]
#![allow(clippy::unnecessary_cast)] // windows-sys constant integer types vary across releases

use std::collections::HashMap;
use std::io;
use std::sync::OnceLock;

use parking_lot::Mutex;
use tokio::net::TcpStream;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::IpHelper::{GetBestInterface, GetBestInterfaceEx};
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::{
    FwpmEngineClose0, FwpmEngineOpen0, FwpmFilterAdd0, FwpmFilterDeleteById0, FwpmSubLayerAdd0,
    FWPM_CONDITION_IP_LOCAL_PORT, FWPM_CONDITION_IP_PROTOCOL, FWPM_FILTER0,
    FWPM_FILTER_CONDITION0, FWPM_LAYER_ALE_AUTH_CONNECT_V4, FWPM_LAYER_ALE_AUTH_CONNECT_V6,
    FWPM_SESSION0, FWPM_SESSION_FLAG_DYNAMIC, FWPM_SUBLAYER0, FWP_ACTION_PERMIT, FWP_MATCH_EQUAL,
    FWP_UINT16, FWP_UINT64, FWP_UINT8,
};
use windows_sys::Win32::Networking::WinSock::{
    bind, getsockname, getsockopt, send, setsockopt, WSAGetLastError, WSAStartup, AF_INET,
    AF_INET6, INVALID_SOCKET, IPPROTO_IP, IPPROTO_IPV6, IPPROTO_TCP, IPPROTO_UDP, MSG_OOB,
    SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6, SOCKADDR_STORAGE, SOCK_STREAM, SOL_SOCKET,
    IPV6_V6ONLY, SO_EXCLUSIVEADDRUSE, SO_RCVBUF, SO_SNDBUF, SO_TYPE, TCP_NODELAY, WSADATA,
};
use windows_sys::Win32::System::Rpc::RPC_C_AUTHN_WINNT;

use super::{emit_log, ConnectedSocketOptions};

// MSDN: IP_UNICAST_IF / IPV6_UNICAST_IF = 31; TCP_MAXRTMS = 0x000E (milliseconds, Vista+).
const IP_UNICAST_IF: i32 = 31;
const IPV6_UNICAST_IF: i32 = 31;
const TCP_MAXRTMS: i32 = 0x000E;
const FWP_E_ALREADY_EXISTS_U32: u32 = 0x8032_0009;
const ERROR_ACCESS_DENIED_U32: u32 = 5;

/// Shared WFP GUIDs (re-used by the src-tauri kill switch; single source of truth).
pub const VELA_PROVIDER: GUID = GUID::from_u128(0x7a1e9c2d_4b3f_4e8a_9d1c_0f5a2b6c0000);
pub const VELA_PERMIT_SUBLAYER: GUID = GUID::from_u128(0x7a1e9c2d_4b3f_4e8a_9d1c_0f5a2b6c0001);
pub const VELA_KS_SUBLAYER: GUID = GUID::from_u128(0x7a1e9c2d_4b3f_4e8a_9d1c_0f5a2b6c0002);

static WFP_ENGINE: OnceLock<usize> = OnceLock::new();
static WFP_UNAVAILABLE: OnceLock<Mutex<bool>> = OnceLock::new();
static PORT_PERMITS: OnceLock<Mutex<HashMap<u16, u64>>> = OnceLock::new();
static UPLINK_V4: OnceLock<Mutex<Option<u32>>> = OnceLock::new();
static UPLINK_V6: OnceLock<Mutex<Option<u32>>> = OnceLock::new();

fn permits() -> &'static Mutex<HashMap<u16, u64>> {
    PORT_PERMITS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn ensure_wsa() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| unsafe {
        let mut data: WSADATA = std::mem::zeroed();
        // Refcount intentionally held for the process lifetime.
        let _ = WSAStartup(0x0202, &mut data);
    });
}

/// Physical uplink interface index (no packets are sent; route lookup only).
pub fn physical_uplink_index(v6: bool) -> Option<u32> {
    let cache = if v6 {
        UPLINK_V6.get_or_init(|| Mutex::new(None))
    } else {
        UPLINK_V4.get_or_init(|| Mutex::new(None))
    };
    if let Some(idx) = *cache.lock() {
        return Some(idx);
    }
    let idx = unsafe {
        let mut best: u32 = 0;
        if v6 {
            // 2606:4700:4700::1111 (Cloudflare DNS v6)
            let mut a: SOCKADDR_IN6 = std::mem::zeroed();
            a.sin6_family = AF_INET6;
            let bytes: [u8; 16] = [
                0x26, 0x06, 0x47, 0x00, 0x47, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0x11, 0x11,
            ];
            std::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                &mut a.sin6_addr as *mut _ as *mut u8,
                16,
            );
            if GetBestInterfaceEx((&a as *const SOCKADDR_IN6).cast::<SOCKADDR>(), &mut best) == 0 {
                Some(best)
            } else {
                None
            }
        } else {
            // 1.1.1.1 in network byte order
            if GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut best) == 0 {
                Some(best)
            } else {
                None
            }
        }
    }?;
    if idx == 0 {
        return None;
    }
    *cache.lock() = Some(idx);
    Some(idx)
}

/// Call on network change (analogue of PhysicalNetworkTracker.kt).
pub fn invalidate_uplink_cache() {
    if let Some(c) = UPLINK_V4.get() {
        *c.lock() = None;
    }
    if let Some(c) = UPLINK_V6.get() {
        *c.lock() = None;
    }
    if let Some(f) = WFP_UNAVAILABLE.get() {
        *f.lock() = false;
    }
}

fn engine() -> Result<usize, u32> {
    if let Some(h) = WFP_ENGINE.get() {
        return Ok(*h);
    }
    ensure_wsa();
    unsafe {
        let mut session: FWPM_SESSION0 = std::mem::zeroed();
        session.flags = FWPM_SESSION_FLAG_DYNAMIC;
        let mut handle: HANDLE = std::ptr::null_mut();
        let rc = FwpmEngineOpen0(
            std::ptr::null(),
            RPC_C_AUTHN_WINNT,
            std::ptr::null_mut(),
            &session,
            &mut handle,
        );
        if rc != 0 {
            return Err(rc);
        }
        let mut sub: FWPM_SUBLAYER0 = std::mem::zeroed();
        sub.subLayerKey = VELA_PERMIT_SUBLAYER;
        sub.weight = u16::MAX;
        let rc = FwpmSubLayerAdd0(handle, &sub, std::ptr::null_mut());
        if rc != 0 && rc != FWP_E_ALREADY_EXISTS_U32 {
            FwpmEngineClose0(handle);
            return Err(rc);
        }
        let _ = WFP_ENGINE.set(handle as usize);
        Ok(handle as usize)
    }
}

fn wfp_permit_local_port(port: u16, proto: u8, v6: bool) -> Result<u64, u32> {
    let h = engine()? as HANDLE;
    unsafe {
        let mut cond: [FWPM_FILTER_CONDITION0; 2] = std::mem::zeroed();
        cond[0].fieldKey = FWPM_CONDITION_IP_LOCAL_PORT;
        cond[0].matchType = FWP_MATCH_EQUAL;
        cond[0].conditionValue.r#type = FWP_UINT16;
        cond[0].conditionValue.Anonymous.uint16 = port;
        cond[1].fieldKey = FWPM_CONDITION_IP_PROTOCOL;
        cond[1].matchType = FWP_MATCH_EQUAL;
        cond[1].conditionValue.r#type = FWP_UINT8;
        cond[1].conditionValue.Anonymous.uint8 = proto;

        let mut weight: u64 = u64::MAX - 1;
        let mut filter: FWPM_FILTER0 = std::mem::zeroed();
        filter.layerKey = if v6 {
            FWPM_LAYER_ALE_AUTH_CONNECT_V6
        } else {
            FWPM_LAYER_ALE_AUTH_CONNECT_V4
        };
        filter.subLayerKey = VELA_PERMIT_SUBLAYER;
        filter.action.r#type = FWP_ACTION_PERMIT;
        filter.weight.r#type = FWP_UINT64;
        filter.weight.Anonymous.uint64 = &mut weight;
        filter.numFilterConditions = 2;
        filter.filterCondition = cond.as_mut_ptr();

        let mut id: u64 = 0;
        let rc = FwpmFilterAdd0(h, &filter, std::ptr::null_mut(), &mut id);
        if rc != 0 {
            return Err(rc);
        }
        permits().lock().insert(port, id);
        Ok(id)
    }
}

pub fn wfp_release_port_permit(port: u16) {
    if let (Some(h), Some(id)) = (WFP_ENGINE.get(), permits().lock().remove(&port)) {
        unsafe {
            FwpmFilterDeleteById0(*h as HANDLE, id);
        }
    }
}

unsafe fn setsockopt_i32(sock: usize, level: i32, opt: i32, val: i32) -> bool {
    unsafe { setsockopt(sock, level, opt, (&val as *const i32).cast(), 4) == 0 }
}

unsafe fn sa_v4(sa: &SOCKADDR_STORAGE) -> &SOCKADDR_IN {
    unsafe { &*(sa as *const SOCKADDR_STORAGE as *const SOCKADDR_IN) }
}
unsafe fn sa_v6(sa: &SOCKADDR_STORAGE) -> &SOCKADDR_IN6 {
    unsafe { &*(sa as *const SOCKADDR_STORAGE as *const SOCKADDR_IN6) }
}

/// Full Windows analogue of `VpnService.protect` + `Network.bindSocket`.
/// Order: sockopts -> bind(:0) -> uplink bind -> WFP permit. Fail-closed without uplink.
pub fn protect_socket_if_needed(sock: usize) -> bool {
    match protect_socket_detailed(sock) {
        Ok(()) => true,
        Err(e) => {
            emit_log(2, &format!("vela-dpi/win: protect failed: {e}"));
            false
        }
    }
}

/// Diagnostic variant: returns the exact failing step + Winsock error code.
/// Uplink bind (`IP_UNICAST_IF`) is the hard anti-loop requirement (fail-closed).
/// The WFP permit is a soft enhancement for kill-switch interop: if the OS rejects
/// it we log and continue, because the uplink bind already prevents tunnel loops.
pub fn protect_socket_detailed(sock: usize) -> Result<(), String> {
    if sock == INVALID_SOCKET {
        return Err("invalid socket handle".into());
    }
    ensure_wsa();
    unsafe {
        let mut st: i32 = 0;
        let mut len: i32 = 4;
        if getsockopt(sock, SOL_SOCKET as i32, SO_TYPE as i32, (&mut st as *mut i32).cast(), &mut len) != 0 {
            return Err(format!("getsockopt(SO_TYPE) wsa={}", WSAGetLastError()));
        }
        let is_tcp = st == SOCK_STREAM as i32;
        let _ = setsockopt_i32(sock, SOL_SOCKET as i32, SO_EXCLUSIVEADDRUSE as i32, 1);
        if is_tcp {
            let _ = setsockopt_i32(sock, IPPROTO_TCP as i32, TCP_NODELAY as i32, 1);
        }

        // Windows getsockname() on an unbound socket fails with WSAEINVAL (10022),
        // unlike Linux. Probe the address family via IPV6_V6ONLY (succeeds only on
        // IPv6 sockets), bind a wildcard address first, THEN read the local port.
        let mut v6only: i32 = 0;
        let mut vl: i32 = 4;
        let v6 = getsockopt(sock, IPPROTO_IPV6 as i32, IPV6_V6ONLY, (&mut v6only as *mut i32).cast(), &mut vl) == 0;

        // Set the egress interface BEFORE bind (some Windows builds reject
        // IP_UNICAST_IF on an already-bound socket).
        let Some(idx) = physical_uplink_index(v6) else {
            return Err("no physical uplink (GetBestInterface failed)".into());
        };
        let ok = if v6 {
            setsockopt_i32(sock, IPPROTO_IPV6 as i32, IPV6_UNICAST_IF, idx as i32)
        } else {
            setsockopt_i32(sock, IPPROTO_IP as i32, IP_UNICAST_IF, idx.to_be() as i32)
        };
        if !ok {
            return Err(format!("setsockopt(UNICAST_IF idx={idx}) wsa={}", WSAGetLastError()));
        }

        let rc = if v6 {
            let mut a: SOCKADDR_IN6 = std::mem::zeroed();
            a.sin6_family = AF_INET6;
            bind(sock, (&a as *const SOCKADDR_IN6).cast(), std::mem::size_of::<SOCKADDR_IN6>() as i32)
        } else {
            let mut a: SOCKADDR_IN = std::mem::zeroed();
            a.sin_family = AF_INET;
            bind(sock, (&a as *const SOCKADDR_IN).cast(), std::mem::size_of::<SOCKADDR_IN>() as i32)
        };
        if rc != 0 {
            return Err(format!("bind(:0) wsa={}", WSAGetLastError()));
        }
        let mut sa: SOCKADDR_STORAGE = std::mem::zeroed();
        let mut sa_len = std::mem::size_of::<SOCKADDR_STORAGE>() as i32;
        if getsockname(sock, (&mut sa as *mut SOCKADDR_STORAGE).cast(), &mut sa_len) != 0 {
            return Err(format!("getsockname(after bind) wsa={}", WSAGetLastError()));
        }
        let port = u16::from_be(if v6 { sa_v6(&sa).sin6_port } else { sa_v4(&sa).sin_port });

        let unavailable = WFP_UNAVAILABLE.get_or_init(|| Mutex::new(false));
        if !*unavailable.lock() {
            let proto = if is_tcp { IPPROTO_TCP as u8 } else { IPPROTO_UDP as u8 };
            match wfp_permit_local_port(port, proto, v6) {
                Ok(_) => {}
                Err(ERROR_ACCESS_DENIED_U32) => {
                    *unavailable.lock() = true;
                    emit_log(1, "vela-dpi/win: WFP permit skipped (no elevation; kill switch inactive)");
                }
                Err(rc) => {
                    emit_log(1, &format!("vela-dpi/win: WFP permit unavailable rc={rc}; uplink bind still protects"));
                }
            }
        }
        Ok(())
    }
}

pub fn apply_pre_connect_tuning(sock: usize, _dst_port: u16, opts: ConnectedSocketOptions) {
    ensure_wsa();
    unsafe {
        let rcv: i32 = if opts.init_rcvbuf_bytes > 0 {
            opts.init_rcvbuf_bytes.clamp(1_024, 1_048_576) as i32
        } else {
            524_288
        };
        let _ = setsockopt_i32(sock, SOL_SOCKET as i32, SO_RCVBUF as i32, rcv);
        let _ = setsockopt_i32(sock, SOL_SOCKET as i32, SO_SNDBUF as i32, 262_144);
        // TCP_USER_TIMEOUT analogue: TCP_MAXRTMS (milliseconds).
        let ms: i32 = if opts.is_mobile { 10_000 } else { 15_000 };
        let _ = setsockopt_i32(sock, IPPROTO_TCP as i32, TCP_MAXRTMS, ms);
    }
}

pub fn apply_post_connect_tuning(_sock: usize, _dst_port: u16, _opts: ConnectedSocketOptions) {
    // TCP_WINDOW_CLAMP is unnecessary on Windows: a small pre-connect rcvbuf does not
    // lock rcv_wscale the way Linux does.
}

pub fn release_clamps(sock: usize, opts: ConnectedSocketOptions) {
    unsafe {
        let rcv: i32 = if opts.restore_rcvbuf_bytes > 0 {
            opts.restore_rcvbuf_bytes.clamp(65_536, 4_194_304) as i32
        } else {
            524_288
        };
        let _ = setsockopt_i32(sock, SOL_SOCKET as i32, SO_RCVBUF as i32, rcv);
    }
}

/// MSG_OOB decoy (analogue of the unix branch): Winsock `send` with MSG_OOB.
pub async fn send_oob(stream: &mut TcpStream, chunk: &[u8], oob_byte: u8) -> io::Result<()> {
    use std::os::windows::io::AsRawSocket;
    if chunk.is_empty() {
        return Ok(());
    }
    let mut buf = Vec::with_capacity(chunk.len() + 1);
    buf.extend_from_slice(chunk);
    buf.push(oob_byte);
    let mut off = 0usize;
    while off < buf.len() {
        stream.writable().await?;
        let sock = stream.as_raw_socket() as usize;
        let res = stream.try_io(tokio::io::Interest::WRITABLE, || unsafe {
            let rc = send(sock, buf[off..].as_ptr(), (buf.len() - off) as i32, MSG_OOB as i32);
            if rc >= 0 {
                Ok(rc as usize)
            } else {
                Err(io::Error::from_raw_os_error(WSAGetLastError()))
            }
        });
        match res {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => off += n,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protect_sets_options_and_binds_port() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let s = tokio::net::TcpSocket::new_v4().unwrap();
            use std::os::windows::io::AsRawSocket;
            let sock = s.as_raw_socket() as usize;
            if let Err(e) = protect_socket_detailed(sock) {
                panic!("protect failed: {e}");
            }
            unsafe {
                let mut v: i32 = 0;
                let mut l: i32 = 4;
                assert_eq!(
                    getsockopt(sock, IPPROTO_TCP as i32, TCP_NODELAY as i32, (&mut v as *mut i32).cast(), &mut l),
                    0
                );
                assert_eq!(v, 1);
                let mut sa: SOCKADDR_STORAGE = std::mem::zeroed();
                let mut sl = std::mem::size_of::<SOCKADDR_STORAGE>() as i32;
                assert_eq!(getsockname(sock, (&mut sa as *mut SOCKADDR_STORAGE).cast(), &mut sl), 0);
                let port = u16::from_be(sa_v4(&sa).sin_port);
                assert_ne!(port, 0);
                wfp_release_port_permit(port);
            }
        });
    }

    #[test]
    fn uplink_index_resolves() {
        assert!(physical_uplink_index(false).is_some());
    }
}

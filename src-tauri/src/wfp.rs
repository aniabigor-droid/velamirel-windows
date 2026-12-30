//! WFP kill switch. Block-all lives in sublayer 0x8000; permits live in the
//! higher-weight sublayer (0xFFFF) shared with the core's socket permits.
//!
//! The engine is opened in a DYNAMIC session: every filter disappears if the
//! process dies, so a crash can never strand the machine offline.
//! `ALE_AUTH_CONNECT` governs NEW connections; established flows are not torn down.
//! Requires elevation (returns Win32 error 5 otherwise).
#![deny(warnings)]
#![allow(clippy::unnecessary_cast)]

use parking_lot::Mutex;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::NetworkManagement::WindowsFilteringPlatform::{
    FwpmEngineClose0, FwpmEngineOpen0, FwpmFilterAdd0, FwpmFilterDeleteById0, FwpmSubLayerAdd0,
    FWPM_CONDITION_FLAGS, FWPM_CONDITION_IP_LOCAL_INTERFACE,
    FWPM_CONDITION_IP_LOCAL_PORT, FWPM_CONDITION_IP_PROTOCOL, FWPM_CONDITION_IP_REMOTE_PORT,
    FWPM_FILTER0, FWPM_FILTER_CONDITION0, FWPM_LAYER_ALE_AUTH_CONNECT_V4,
    FWPM_LAYER_ALE_AUTH_CONNECT_V6, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4,
    FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6, FWPM_SESSION0, FWPM_SESSION_FLAG_DYNAMIC, FWPM_SUBLAYER0,
    FWP_ACTION_BLOCK, FWP_ACTION_PERMIT, FWP_CONDITION_FLAG_IS_LOOPBACK, FWP_MATCH_EQUAL,
    FWP_MATCH_FLAGS_ALL_SET, FWP_UINT16, FWP_UINT32, FWP_UINT64, FWP_UINT8,
};
use windows_sys::Win32::Networking::WinSock::{IPPROTO_ICMPV6, IPPROTO_UDP};
use windows_sys::Win32::System::Rpc::RPC_C_AUTHN_WINNT;

/// Same GUIDs as the core permit sublayer (vela-dpi/src/sys/windows.rs).
const KS_SUBLAYER: GUID = GUID::from_u128(0x7a1e9c2d_4b3f_4e8a_9d1c_0f5a2b6c0002);
const PERMIT_SUBLAYER: GUID = GUID::from_u128(0x7a1e9c2d_4b3f_4e8a_9d1c_0f5a2b6c0001);
const FWP_E_ALREADY_EXISTS_U32: u32 = 0x8032_0009;
pub const ERROR_ACCESS_DENIED: u32 = 5;

static ENGINE: Mutex<Option<usize>> = Mutex::new(None);
static FILTER_IDS: Mutex<Vec<u64>> = Mutex::new(Vec::new());

fn layers() -> [GUID; 4] {
    [
        FWPM_LAYER_ALE_AUTH_CONNECT_V4,
        FWPM_LAYER_ALE_AUTH_CONNECT_V6,
        FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4,
        FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6,
    ]
}

unsafe fn add(
    h: HANDLE,
    layer: GUID,
    action: u32,
    conds: &mut [FWPM_FILTER_CONDITION0],
) -> Result<u64, u32> {
    let mut weight: u64 = if action == FWP_ACTION_BLOCK { 0x1000 } else { u64::MAX - 1 };
    let mut f: FWPM_FILTER0 = std::mem::zeroed();
    f.layerKey = layer;
    f.subLayerKey = if action == FWP_ACTION_BLOCK { KS_SUBLAYER } else { PERMIT_SUBLAYER };
    f.action.r#type = action;
    f.weight.r#type = FWP_UINT64;
    f.weight.Anonymous.uint64 = &mut weight;
    f.numFilterConditions = conds.len() as u32;
    f.filterCondition = conds.as_mut_ptr();
    let mut id: u64 = 0;
    let rc = FwpmFilterAdd0(h, &f, std::ptr::null_mut(), &mut id);
    if rc != 0 {
        return Err(rc);
    }
    FILTER_IDS.lock().push(id);
    Ok(id)
}

fn cond(field: GUID) -> FWPM_FILTER_CONDITION0 {
    let mut c: FWPM_FILTER_CONDITION0 = unsafe { std::mem::zeroed() };
    c.fieldKey = field;
    c.matchType = FWP_MATCH_EQUAL;
    c
}
fn cond_u8(field: GUID, v: u8) -> FWPM_FILTER_CONDITION0 {
    let mut c = cond(field);
    c.conditionValue.r#type = FWP_UINT8;
    c.conditionValue.Anonymous.uint8 = v;
    c
}
fn cond_u16(field: GUID, v: u16) -> FWPM_FILTER_CONDITION0 {
    let mut c = cond(field);
    c.conditionValue.r#type = FWP_UINT16;
    c.conditionValue.Anonymous.uint16 = v;
    c
}
unsafe fn cond_u64(field: GUID, v: &mut u64) -> FWPM_FILTER_CONDITION0 {
    let mut c = cond(field);
    c.conditionValue.r#type = FWP_UINT64;
    c.conditionValue.Anonymous.uint64 = v;
    c
}
fn cond_loopback() -> FWPM_FILTER_CONDITION0 {
    let mut c = cond(FWPM_CONDITION_FLAGS);
    c.matchType = FWP_MATCH_FLAGS_ALL_SET;
    c.conditionValue.r#type = FWP_UINT32;
    c.conditionValue.Anonymous.uint32 = FWP_CONDITION_FLAG_IS_LOOPBACK;
    c
}

unsafe fn open_engine() -> Result<HANDLE, u32> {
    let mut session: FWPM_SESSION0 = std::mem::zeroed();
    session.flags = FWPM_SESSION_FLAG_DYNAMIC;
    let mut h: HANDLE = std::ptr::null_mut();
    let rc = FwpmEngineOpen0(
        std::ptr::null(),
        RPC_C_AUTHN_WINNT,
        std::ptr::null_mut(),
        &session,
        &mut h,
    );
    if rc != 0 {
        return Err(rc);
    }
    for (key, weight) in [(KS_SUBLAYER, 0x8000u16), (PERMIT_SUBLAYER, u16::MAX)] {
        let mut sub: FWPM_SUBLAYER0 = std::mem::zeroed();
        sub.subLayerKey = key;
        sub.weight = weight;
        let rc = FwpmSubLayerAdd0(h, &sub, std::ptr::null_mut());
        if rc != 0 && rc != FWP_E_ALREADY_EXISTS_U32 {
            FwpmEngineClose0(h);
            return Err(rc);
        }
    }
    Ok(h)
}

unsafe fn install(h: HANDLE, wintun_luid: u64, block_all: bool) -> Result<(), u32> {
    if block_all {
        for l in layers() {
            add(h, l, FWP_ACTION_BLOCK, &mut [])?;
        }
    }
    // Loopback must stay open on all four layers (local IPC + our own SOCKS5).
    let mut cl = cond_loopback();
    for l in layers() {
        add(h, l, FWP_ACTION_PERMIT, std::slice::from_mut(&mut cl))?;
    }
    // The tunnel adapter itself.
    if wintun_luid != 0 {
        let mut luid = wintun_luid;
        let mut cw = cond_u64(FWPM_CONDITION_IP_LOCAL_INTERFACE, &mut luid);
        for l in layers() {
            add(h, l, FWP_ACTION_PERMIT, std::slice::from_mut(&mut cw))?;
        }
    }
    // DHCP: request out (remote 67) and reply in (local 68).
    let mut out = [
        cond_u8(FWPM_CONDITION_IP_PROTOCOL, IPPROTO_UDP as u8),
        cond_u16(FWPM_CONDITION_IP_REMOTE_PORT, 67),
    ];
    add(h, FWPM_LAYER_ALE_AUTH_CONNECT_V4, FWP_ACTION_PERMIT, &mut out)?;
    let mut inbound = [
        cond_u8(FWPM_CONDITION_IP_PROTOCOL, IPPROTO_UDP as u8),
        cond_u16(FWPM_CONDITION_IP_LOCAL_PORT, 68),
    ];
    add(h, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4, FWP_ACTION_PERMIT, &mut inbound)?;
    // ICMPv6 must pass or IPv6 neighbour discovery dies. windows-sys 0.59 does not
    // export the ICMP-type condition constant, so the permit is protocol-wide
    // rather than type-scoped (133..137). No leak surface is added: ICMPv6 carries
    // no TCP/UDP payload. Narrowing to NDP types requires the SDK GUID.
    let mut v6_out = [cond_u8(FWPM_CONDITION_IP_PROTOCOL, IPPROTO_ICMPV6 as u8)];
    add(h, FWPM_LAYER_ALE_AUTH_CONNECT_V6, FWP_ACTION_PERMIT, &mut v6_out)?;
    let mut v6_in = [cond_u8(FWPM_CONDITION_IP_PROTOCOL, IPPROTO_ICMPV6 as u8)];
    add(h, FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6, FWP_ACTION_PERMIT, &mut v6_in)?;
    Ok(())
}

/// Arms permits BEFORE the block filters exist, so enabling the switch later
/// cannot drop the tunnel's own traffic. Safe to call without blocking.
pub fn prearm_permits(wintun_luid: u64) -> Result<usize, u32> {
    unsafe {
        let h = open_engine()?;
        if let Err(rc) = install(h, wintun_luid, false) {
            FwpmEngineClose0(h);
            return Err(rc);
        }
        let n = FILTER_IDS.lock().len();
        *ENGINE.lock() = Some(h as usize);
        Ok(n)
    }
}

/// Full kill switch: block everything except loopback, the tunnel adapter, DHCP and NDP.
pub fn enable_kill_switch(wintun_luid: u64) -> Result<(), u32> {
    unsafe {
        let h = open_engine()?;
        if let Err(rc) = install(h, wintun_luid, true) {
            for id in FILTER_IDS.lock().drain(..) {
                FwpmFilterDeleteById0(h, id);
            }
            FwpmEngineClose0(h);
            return Err(rc);
        }
        *ENGINE.lock() = Some(h as usize);
        Ok(())
    }
}

pub fn disable_kill_switch() {
    let mut g = ENGINE.lock();
    if let Some(h) = g.take() {
        unsafe {
            for id in FILTER_IDS.lock().drain(..) {
                FwpmFilterDeleteById0(h as HANDLE, id);
            }
            // Closing a dynamic session removes anything left behind.
            FwpmEngineClose0(h as HANDLE);
        }
    }
}

pub fn is_active() -> bool {
    ENGINE.lock().is_some()
}

pub fn filter_count() -> usize {
    FILTER_IDS.lock().len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{SocketAddr, TcpStream};
    use std::time::Duration;

    fn can_connect() -> bool {
        let a: SocketAddr = "1.1.1.1:443".parse().unwrap();
        TcpStream::connect_timeout(&a, Duration::from_secs(3)).is_ok()
    }

    /// CI-safe: installs permit filters only (no system-wide block), verifies they
    /// exist and are removed. Without elevation the documented error 5 is expected.
    #[test]
    fn permit_plumbing_creates_and_removes_filters() {
        match prearm_permits(0) {
            Ok(n) => {
                assert!(n >= 4, "loopback permits for 4 layers expected, got {n}");
                assert!(is_active());
                assert_eq!(filter_count(), n);
                disable_kill_switch();
                assert!(!is_active());
                assert_eq!(filter_count(), 0);
            }
            Err(ERROR_ACCESS_DENIED) => {
                assert!(!is_active(), "no session may be left open on failure");
            }
            Err(rc) => panic!("unexpected WFP error {rc}"),
        }
    }

    /// MANUAL ONLY — blocks ALL new outbound connections system-wide.
    /// Never run this on a CI runner: it would cut the runner's own control channel.
    /// Run on a disposable Windows 11 VM: `cargo test --lib -- --ignored kill_switch_blocks`
    #[test]
    #[ignore = "manual only: blocks all new outbound traffic system-wide"]
    fn kill_switch_blocks_new_connections_and_releases() {
        enable_kill_switch(0).expect("requires elevation");
        assert!(is_active());
        assert!(!can_connect(), "new outbound must be blocked");
        disable_kill_switch();
        assert!(!is_active());
        assert!(can_connect(), "connectivity must be restored");
    }
}

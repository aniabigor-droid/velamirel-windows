//! Wintun adapter/session pump for Windows (analogue of the Android TUN fd).
//!
//! Loads `wintun.dll` (WHQL-signed, WireGuard LLC) dynamically, creates the adapter,
//! runs a 4 MiB ring session and feeds the shared `run_tun_packet_router`.
//! Virtual addressing/DNS mirrors `vela-dns` invariants (192.0.2.3 / 2001:db8:1111::3).
//! Routes are installed as /1 pairs (ADR-05) so LAN routes survive and a crash
//! cannot strand the machine.
#![deny(warnings)]
#![allow(clippy::unnecessary_cast)]

use std::io;
use std::time::Duration;

use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{GetLastError, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::WaitForSingleObject;

type AdapterHandle = *mut std::ffi::c_void;
type SessionHandle = *mut std::ffi::c_void;

struct WintunApi {
    _lib: libloading::Library, // keeps the DLL loaded for the fn pointers below
    create: unsafe extern "system" fn(*const u16, *const u16, *const GUID) -> AdapterHandle,
    close: unsafe extern "system" fn(AdapterHandle),
    start: unsafe extern "system" fn(AdapterHandle, u32) -> SessionHandle,
    end: unsafe extern "system" fn(SessionHandle),
    read_event: unsafe extern "system" fn(SessionHandle) -> HANDLE,
    recv: unsafe extern "system" fn(SessionHandle, *mut u32) -> *mut u8,
    release: unsafe extern "system" fn(SessionHandle, *const u8),
    alloc: unsafe extern "system" fn(SessionHandle, u32) -> *mut u8,
    send: unsafe extern "system" fn(SessionHandle, *const u8),
    luid: unsafe extern "system" fn(AdapterHandle, *mut u64),
}

pub struct WintunTun {
    api: &'static WintunApi,
    adapter: AdapterHandle,
    session: SessionHandle,
    read_event: HANDLE,
    pub luid: u64,
}
// SAFETY: the Wintun session supports concurrent send; recv has a single consumer
// (the rx pump thread). All handles live until Drop.
unsafe impl Send for WintunTun {}
unsafe impl Sync for WintunTun {}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl WintunTun {
    fn api() -> io::Result<&'static WintunApi> {
        static API: std::sync::OnceLock<WintunApi> = std::sync::OnceLock::new();
        if let Some(a) = API.get() {
            return Ok(a);
        }
        unsafe {
            let lib = libloading::Library::new("wintun.dll")
                .map_err(|e| io::Error::new(io::ErrorKind::NotFound, format!("wintun.dll: {e}")))?;
            macro_rules! sym {
                ($n:literal) => {
                    *lib.get::<_>(concat!($n, "\0").as_bytes())
                        .map_err(|e| io::Error::other(e))?
                };
            }
            let api = WintunApi {
                create: sym!("WintunCreateAdapter"),
                close: sym!("WintunCloseAdapter"),
                start: sym!("WintunStartSession"),
                end: sym!("WintunEndSession"),
                read_event: sym!("WintunGetReadWaitEvent"),
                recv: sym!("WintunReceivePacket"),
                release: sym!("WintunReleaseReceivePacket"),
                alloc: sym!("WintunAllocateSendPacket"),
                send: sym!("WintunSendPacket"),
                luid: sym!("WintunGetAdapterLUID"),
                _lib: lib,
            };
            let _ = API.set(api);
            Ok(API.get().unwrap())
        }
    }

    /// Creates the adapter, starts a 4 MiB session and configures addressing/DNS/routes.
    /// Requires elevation (Wintun driver contract).
    pub fn create(name: &str) -> io::Result<Self> {
        let api = Self::api()?;
        unsafe {
            let adapter = (api.create)(
                wide(name).as_ptr(),
                wide("VelaMirel").as_ptr(),
                std::ptr::null(),
            );
            if adapter.is_null() {
                return Err(io::Error::from_raw_os_error(GetLastError() as i32));
            }
            let session = (api.start)(adapter, 0x40_0000); // 4 MiB ring
            if session.is_null() {
                let e = io::Error::from_raw_os_error(GetLastError() as i32);
                (api.close)(adapter);
                return Err(e);
            }
            let mut luid: u64 = 0;
            (api.luid)(adapter, &mut luid);
            let tun = Self {
                api,
                adapter,
                session,
                read_event: (api.read_event)(session),
                luid,
            };
            if let Err(e) = tun.configure_network(name) {
                drop(tun);
                return Err(e);
            }
            Ok(tun)
        }
    }

    fn configure_network(&self, name: &str) -> io::Result<()> {
        let dns4 = vela_dns::VIRTUAL_TUN_DNS_V4;
        let dns6 = vela_dns::VIRTUAL_TUN_DNS_V6;
        let iface = format!("name={name}");
        let cmds: Vec<Vec<String>> = vec![
            vec!["interface","ipv4","set","address",&iface,"source=static","address=192.0.2.1","mask=255.255.255.0","store=active"],
            vec!["interface","ipv6","set","address",&iface,&format!("address=2001:db8:1111::1/64"),"store=active"],
            vec!["interface","ipv4","set","dnsservers",&iface,"static",&dns4.to_string(),"primary","validate=no","store=active"],
            vec!["interface","ipv6","set","dnsservers",&iface,"static",&dns6.to_string(),"primary","validate=no","store=active"],
            vec!["interface","ipv4","add","route","0.0.0.0/1",&iface,"nexthop=0.0.0.0","metric=1","store=active"],
            vec!["interface","ipv4","add","route","128.0.0.0/1",&iface,"nexthop=0.0.0.0","metric=1","store=active"],
            vec!["interface","ipv6","add","route","::/1",&iface,"metric=1","store=active"],
            vec!["interface","ipv6","add","route","8000::/1",&iface,"metric=1","store=active"],
        ].into_iter().map(|v| v.into_iter().map(String::from).collect()).collect();
        for args in cmds {
            let out = std::process::Command::new("netsh").args(&args).output()?;
            if !out.status.success() {
                return Err(io::Error::other(format!(
                    "netsh {:?}: {}",
                    args,
                    String::from_utf8_lossy(&out.stderr)
                )));
            }
        }
        Ok(())
    }

    /// Blocking receive with timeout so the pump can observe shutdown.
    pub fn recv_timeout(&self, timeout: Duration) -> io::Result<Option<Vec<u8>>> {
        unsafe {
            let wait = WaitForSingleObject(self.read_event, timeout.as_millis() as u32);
            if wait != WAIT_OBJECT_0 {
                return Ok(None);
            }
            let mut size: u32 = 0;
            let ptr = (self.api.recv)(self.session, &mut size);
            if ptr.is_null() {
                return Ok(None); // ERROR_NO_MORE_ITEMS: spurious wakeup
            }
            let pkt = std::slice::from_raw_parts(ptr, size as usize).to_vec();
            (self.api.release)(self.session, ptr);
            Ok(Some(pkt))
        }
    }

    pub fn send(&self, pkt: &[u8]) -> io::Result<()> {
        unsafe {
            let dst = (self.api.alloc)(self.session, pkt.len() as u32);
            if dst.is_null() {
                return Err(io::Error::from_raw_os_error(GetLastError() as i32));
            }
            std::ptr::copy_nonoverlapping(pkt.as_ptr(), dst, pkt.len());
            (self.api.send)(self.session, dst);
            Ok(())
        }
    }
}

impl Drop for WintunTun {
    fn drop(&mut self) {
        unsafe {
            (self.api.end)(self.session);
            (self.api.close)(self.adapter);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checksum(data: &[u8]) -> u16 {
        let mut sum: u32 = 0;
        let mut i = 0;
        while i + 1 < data.len() {
            sum += u16::from_be_bytes([data[i], data[i + 1]]) as u32;
            i += 2;
        }
        if i < data.len() {
            sum += (data[i] as u32) << 8;
        }
        while sum >> 16 != 0 {
            sum = (sum & 0xFFFF) + (sum >> 16);
        }
        !(sum as u16)
    }

    /// RAII guard: the default Public firewall profile blocks inbound ICMPv4
    /// echo, so the kernel would never answer our injected request. Allow echo
    /// for the test duration only; the rule is removed on Drop (even on panic).
    struct IcmpFirewallRule;
    impl IcmpFirewallRule {
        const NAME: &'static str = "VelaMirelTest-ICMPv4-Echo";
        fn add() -> io::Result<Self> {
            let out = std::process::Command::new("netsh")
                .args([
                    "advfirewall", "firewall", "add", "rule",
                    &format!("name={}", Self::NAME),
                    "dir=in", "action=allow", "protocol=icmpv4:8,any", "profile=any",
                ])
                .output()?;
            if !out.status.success() {
                return Err(io::Error::other(format!(
                    "firewall rule add: {}",
                    String::from_utf8_lossy(&out.stderr)
                )));
            }
            Ok(Self)
        }
    }
    impl Drop for IcmpFirewallRule {
        fn drop(&mut self) {
            let _ = std::process::Command::new("netsh")
                .args([
                    "advfirewall", "firewall", "delete", "rule",
                    &format!("name={}", Self::NAME),
                ])
                .output();
        }
    }

    /// Requires elevation + wintun.dll on PATH (CI provides both).
    /// Real round-trip: ICMP echo request from a synthetic host 192.0.2.2 to the
    /// adapter address 192.0.2.1; the kernel reply must come back through recv.
    #[test]
    #[ignore = "requires admin + wintun.dll"]
    fn wintun_ping_roundtrip_and_drop() {
        let _fw = IcmpFirewallRule::add().expect("firewall rule (admin?)");
        let tun = WintunTun::create("VelaMirelTest").expect("adapter create (admin?)");
        assert_ne!(tun.luid, 0);

        // ICMP echo request: type 8, code 0, id 0x1234, seq 1, 8 payload bytes
        let mut icmp = vec![8u8, 0, 0, 0, 0x12, 0x34, 0x00, 0x01];
        icmp.extend_from_slice(b"velaping");
        let csum = checksum(&icmp);
        icmp[2..4].copy_from_slice(&csum.to_be_bytes());

        let total = (20 + icmp.len()) as u16;
        let mut ip = vec![
            0x45, 0x00,
            (total >> 8) as u8, total as u8,
            0x00, 0x01, 0x00, 0x00,
            64, 1, 0, 0,
            192, 0, 2, 2,
            192, 0, 2, 1,
        ];
        let hc = checksum(&ip);
        ip[10..12].copy_from_slice(&hc.to_be_bytes());
        ip.extend_from_slice(&icmp);

        // Re-send periodically: right after netsh the address may still be
        // tentative (DAD) and the first request can be dropped by the stack.
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        let mut next_send = std::time::Instant::now();
        let mut got_reply = false;
        while std::time::Instant::now() < deadline {
            if std::time::Instant::now() >= next_send {
                tun.send(&ip).expect("send echo request");
                next_send = std::time::Instant::now() + Duration::from_millis(500);
            }
            if let Ok(Some(pkt)) = tun.recv_timeout(Duration::from_millis(100)) {
                if pkt.len() >= 28
                    && pkt[0] >> 4 == 4
                    && pkt[9] == 1
                    && pkt[20] == 0
                    && pkt[12..16] == [192, 0, 2, 1]
                    && pkt[24..26] == [0x12, 0x34]
                {
                    got_reply = true; // ICMP echo reply from our adapter, matching id
                    break;
                }
            }
        }
        assert!(got_reply, "expected ICMP echo reply through Wintun session");
        drop(tun); // EndSession + CloseAdapter must not panic
    }

    #[test]
    #[ignore = "requires wintun.dll"]
    fn wintun_dll_loads() {
        assert!(WintunTun::api().is_ok());
    }
}

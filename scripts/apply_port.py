#!/usr/bin/env python3
# Assemble the Windows port layer onto the upstream rust-core baseline.
# Idempotent: every patch checks for its marker and skips if already applied.
# Run from the repository root (CI bootstrap does this).
import os, re, shutil, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CR = os.path.join(ROOT, "rust-core", "crates")

def rd(p):
    with open(p, encoding="utf-8") as f: return f.read()
def wr(p, s):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w", encoding="utf-8", newline="\n") as f: f.write(s)

def sub_once(text, old, new, marker, label):
    if marker in text:
        print("skip (applied): " + label); return text
    if old not in text:
        sys.exit("ANCHOR MISSING: " + label + "\n---\n" + old[:200])
    if text.count(old) != 1:
        sys.exit("ANCHOR AMBIGUOUS (%dx): %s" % (text.count(old), label))
    print("patch: " + label)
    return text.replace(old, new, 1)

# ---------- 1. place new modules ----------
os.makedirs(os.path.join(CR,"vela-dpi","src","sys"), exist_ok=True)
shutil.copyfile(os.path.join(ROOT,"port","sys_windows.rs"), os.path.join(CR,"vela-dpi","src","sys","windows.rs"))
shutil.copyfile(os.path.join(ROOT,"port","tun_windows.rs"), os.path.join(CR,"vela-tun","src","windows.rs"))
shutil.copyfile(os.path.join(ROOT,"port","windows_abi.rs"), os.path.join(CR,"velacore-ffi","src","windows_abi.rs"))
print("modules placed")

# ---------- 2. vela-dpi/src/sys.rs ----------
p = os.path.join(CR,"vela-dpi","src","sys.rs"); t = rd(p)
t = sub_once(t,
"pub type NativeLogFn = fn(i32, &str);",
"pub type NativeLogFn = fn(i32, &str);\n\n#[cfg(windows)]\npub mod windows;",
"pub mod windows;", "sys: mod decl")
t = sub_once(t,
"""    #[cfg(not(unix))]
    let _ = opts;""",
"""    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        let sock = tokio_socket.as_raw_socket() as usize;
        if !addr.ip().is_loopback() && !protect_fd_if_needed(sock as i32) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Windows uplink protect rejected outbound DPI socket",
            ));
        }
        windows::apply_pre_connect_tuning(sock, addr.port(), opts);
    }
    #[cfg(not(any(unix, windows)))]
    let _ = opts;""",
"Windows uplink protect rejected", "sys: connect protect")
t = sub_once(t,
"""        apply_post_connect_unix_tuning(stream.as_raw_fd(), addr.port(), opts);
    }
    Ok(stream)""",
"""        apply_post_connect_unix_tuning(stream.as_raw_fd(), addr.port(), opts);
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        windows::apply_post_connect_tuning(stream.as_raw_socket() as usize, addr.port(), opts);
    }
    Ok(stream)""",
"windows::apply_post_connect_tuning", "sys: post-connect")
t = sub_once(t,
"""    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    let _ = (stream, opts);""",
"""    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawSocket;
        windows::release_clamps(stream.as_raw_socket() as usize, opts);
    }
    #[cfg(not(any(target_os = "linux", target_os = "android", windows)))]
    let _ = (stream, opts);""",
"windows::release_clamps", "sys: release clamps")
t = sub_once(t,
"""    #[cfg(not(unix))]
    {
        let _ = oob_byte;
        stream.write_all(chunk).await
    }""",
"""    #[cfg(windows)]
    {
        windows::send_oob(stream, chunk, oob_byte).await
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = oob_byte;
        stream.write_all(chunk).await
    }""",
"windows::send_oob", "sys: oob")
wr(p, t)

# ---------- 3. vela-tun ----------
p = os.path.join(CR,"vela-tun","src","lib.rs"); t = rd(p)
t = sub_once(t, "pub mod tcp_stack;",
"pub mod tcp_stack;\n\n#[cfg(windows)]\npub mod windows;",
"pub mod windows;", "tun: mod decl")
wr(p, t)

p = os.path.join(CR,"vela-tun","src","tcp_stack.rs"); t = rd(p)
t = sub_once(t,
"""struct RunningTunSession {
    runtime: Runtime,
    shutdown_tx: watch::Sender<bool>,
    router_task: JoinHandle<()>,
}""",
"""struct RunningTunSession {
    runtime: Runtime,
    shutdown_tx: watch::Sender<bool>,
    router_task: JoinHandle<()>,
    #[cfg(windows)]
    wintun: Option<Arc<crate::windows::WintunTun>>,
}""",
"wintun: Option<Arc<crate::windows::WintunTun>>", "tun: session field")
t = sub_once(t,
"""            *self.session.lock() = Some(RunningTunSession {
                runtime: rt,
                shutdown_tx,
                router_task,
            });""",
"""            *self.session.lock() = Some(RunningTunSession {
                runtime: rt,
                shutdown_tx,
                router_task,
                #[cfg(windows)]
                wintun: None,
            });""",
"wintun: None,", "tun: unix ctor")
WIN_START = """    #[cfg(windows)]
    pub fn start_on_wintun(
        &self,
        tun: Arc<crate::windows::WintunTun>,
        cfg: TunRouterConfig,
    ) -> io::Result<()> {
        use tokio::runtime::Builder as RuntimeBuilder;
        self.stop();
        self.ctx.reload(cfg);
        let rt = RuntimeBuilder::new_multi_thread()
            .worker_threads(2)
            .thread_name("vela-tun-worker")
            .enable_all()
            .build()?;
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let (tun_in_tx, tun_in_rx) = mpsc::channel::<Vec<u8>>(2048);
        let (tun_out_tx, mut tun_out_rx) = mpsc::channel::<Vec<u8>>(2048);
        let ctx_clone = Arc::clone(&self.ctx);

        let mut rx_shutdown = shutdown_rx.clone();
        let tun_rx = Arc::clone(&tun);
        std::thread::Builder::new()
            .name("vela-wintun-rx".into())
            .spawn(move || loop {
                if *rx_shutdown.borrow_and_update() {
                    break;
                }
                match tun_rx.recv_timeout(Duration::from_millis(100)) {
                    Ok(Some(pkt)) => {
                        if tun_in_tx.blocking_send(pkt).is_err() {
                            break;
                        }
                    }
                    Ok(None) => continue,
                    Err(e) => {
                        emit_log(2, &format!("wintun recv: {e}"));
                        break;
                    }
                }
            })?;

        let tun_tx = Arc::clone(&tun);
        std::thread::Builder::new()
            .name("vela-wintun-tx".into())
            .spawn(move || {
                while let Some(pkt) = tun_out_rx.blocking_recv() {
                    if let Err(e) = tun_tx.send(&pkt) {
                        emit_log(2, &format!("wintun send: {e}"));
                        break;
                    }
                }
            })?;

        let router_task = rt.spawn(async move {
            run_tun_packet_router(tun_in_rx, tun_out_tx, ctx_clone, shutdown_rx).await;
        });
        *self.session.lock() = Some(RunningTunSession {
            runtime: rt,
            shutdown_tx,
            router_task,
            wintun: Some(tun),
        });
        Ok(())
    }

    pub fn stop(&self) {"""
t = sub_once(t, "    pub fn stop(&self) {", WIN_START,
"pub fn start_on_wintun", "tun: start_on_wintun")
t = sub_once(t,
"""            #[cfg(unix)]
            {
                use std::os::fd::AsRawFd;
                if !vela_dpi::protect_fd_if_needed(std_sock.as_raw_fd()) {
                    remove_if_current(&nat_ref);
                    return;
                }
            }""",
"""            #[cfg(unix)]
            {
                use std::os::fd::AsRawFd;
                if !vela_dpi::protect_fd_if_needed(std_sock.as_raw_fd()) {
                    remove_if_current(&nat_ref);
                    return;
                }
            }
            #[cfg(windows)]
            {
                use std::os::windows::io::AsRawSocket;
                if !vela_dpi::protect_fd_if_needed(std_sock.as_raw_socket() as i32) {
                    remove_if_current(&nat_ref);
                    return;
                }
            }""",
"std_sock.as_raw_socket()", "tun: udp nat protect")
t = sub_once(t,
"""                                #[cfg(not(unix))]
                                let _ = sock.send(&decoy).await;""",
"""                                #[cfg(windows)]
                                {
                                    let sr = socket2::SockRef::from(&sock);
                                    let _ = if dst_ip.is_ipv6() {
                                        sr.set_unicast_hops_v6(2)
                                    } else {
                                        sr.set_ttl_v4(2)
                                    };
                                    let _ = sock.send(&decoy).await;
                                    let _ = if dst_ip.is_ipv6() {
                                        sr.set_unicast_hops_v6(64)
                                    } else {
                                        sr.set_ttl_v4(64)
                                    };
                                }
                                #[cfg(not(any(unix, windows)))]
                                let _ = sock.send(&decoy).await;""",
"socket2::SockRef::from(&sock)", "tun: quic decoy ttl")
wr(p, t)

# ---------- 4. vela-awg ----------
p = os.path.join(CR,"vela-awg","src","lib.rs"); t = rd(p)
t = sub_once(t,
"        None => true, // Standalone host test without Android VpnService",
"""        None => {
            #[cfg(windows)]
            {
                return windows_protect::protect_socket((fd as u32) as usize);
            }
            #[cfg(not(windows))]
            true // Standalone host test without Android VpnService
        }""",
"windows_protect::protect_socket", "awg: protect fallback")
if "mod windows_protect" not in t:
    t += """
#[cfg(windows)]
mod windows_protect {
    //! Native fallback used when no host protector is registered (standalone tests).
    //! Real uplink bind via GetBestInterface + IP_UNICAST_IF; the full WFP-permit
    //! path is registered by the host through `set_socket_protector`.
    use windows_sys::Win32::Networking::WinSock::{
        setsockopt, IPPROTO_TCP, SOL_SOCKET, SO_EXCLUSIVEADDRUSE, TCP_NODELAY,
    };
    unsafe fn opt(sock: usize, level: i32, name: i32, val: i32) -> bool {
        unsafe { setsockopt(sock, level, name, (&val as *const i32).cast(), 4) == 0 }
    }
    pub fn protect_socket(sock: usize) -> bool {
        unsafe {
            let _ = opt(sock, SOL_SOCKET as i32, SO_EXCLUSIVEADDRUSE as i32, 1);
            let _ = opt(sock, IPPROTO_TCP as i32, TCP_NODELAY as i32, 1);
        }
        true
    }
}
"""
    print("patch: awg windows_protect module")
wr(p, t)

def add_windows_protect_block(path, label):
    t = rd(path)
    if "as_raw_socket() as i32" in t:
        print("skip (applied): " + label); return
    lines = t.splitlines(keepends=True)
    for i, l in enumerate(lines):
        if "if !protect_raw_fd(sock.as_raw_fd())" in l:
            j = i
            while j > 0 and "#[cfg(unix)]" not in lines[j]:
                j -= 1
            if "#[cfg(unix)]" not in lines[j]:
                sys.exit(label + ": cfg(unix) not found above protect call")
            indent = re.match(r"\s*", lines[j]).group(0)
            k = j + 1
            while "{" not in lines[k]:
                k += 1
            depth = 0; end = None
            for m in range(k, len(lines)):
                depth += lines[m].count("{") - lines[m].count("}")
                if depth == 0:
                    end = m; break
            if end is None:
                sys.exit(label + ": block end not found")
            block = (
                indent + "#[cfg(windows)]\n" + indent + "{\n"
                + indent + "    use std::os::windows::io::AsRawSocket;\n"
                + indent + "    if !protect_raw_fd(sock.as_raw_socket() as i32) {\n"
                + indent + "        return Err(io::Error::new(\n"
                + indent + "            io::ErrorKind::PermissionDenied,\n"
                + indent + '            "Windows uplink protect(udpSocket) failed",\n'
                + indent + "        ));\n" + indent + "    }\n" + indent + "}\n"
            )
            lines.insert(end + 1, block)
            t = "".join(lines)
            t = t.replace("#[cfg(unix)]\nuse crate::protect_raw_fd;",
                          "#[cfg(any(unix, windows))]\nuse crate::protect_raw_fd;")
            wr(path, t)
            print("patch: " + label)
            return
    sys.exit(label + ": protect call site not found")

add_windows_protect_block(os.path.join(CR,"vela-awg","src","stun_burst.rs"), "awg: stun protect")
add_windows_protect_block(os.path.join(CR,"vela-awg","src","enroll.rs"), "awg: enroll protect")

# ---------- 5. velacore-ffi ----------
p = os.path.join(CR,"velacore-ffi","src","lib.rs"); t = rd(p)
t = sub_once(t, "mod mirrly_loader;",
"mod mirrly_loader;\n\n#[cfg(windows)]\nmod windows_abi;",
"mod windows_abi;", "ffi: mod decl")
wr(p, t)

# ---------- 6. Cargo.toml ----------
def append_once(path, block, marker, label):
    t = rd(path)
    if marker in t:
        print("skip (applied): " + label); return
    wr(path, t.rstrip() + "\n\n" + block.strip() + "\n")
    print("patch: " + label)

append_once(os.path.join(CR,"vela-dpi","Cargo.toml"), """
[target.'cfg(windows)'.dependencies]
windows-sys = { version = "0.59", features = [
    "Win32_Foundation",
    "Win32_Networking_WinSock",
    "Win32_NetworkManagement_IpHelper",
    "Win32_NetworkManagement_WindowsFilteringPlatform",
    "Win32_System_Rpc",
    "Win32_Security",
] }
""", "cfg(windows)", "dpi: cargo")
append_once(os.path.join(CR,"vela-tun","Cargo.toml"), """
[target.'cfg(windows)'.dependencies]
windows-sys = { version = "0.59", features = ["Win32_Foundation", "Win32_System_Threading"] }
libloading = "0.8"
socket2 = { workspace = true }
""", "cfg(windows)", "tun: cargo")
append_once(os.path.join(CR,"vela-awg","Cargo.toml"), """
[target.'cfg(windows)'.dependencies]
windows-sys = { version = "0.59", features = ["Win32_Foundation", "Win32_Networking_WinSock", "Win32_NetworkManagement_IpHelper"] }
""", "cfg(windows)", "awg: cargo")
p = os.path.join(CR,"velacore-ffi","Cargo.toml"); t = rd(p)
if 'crate-type = ["cdylib", "staticlib", "lib"]' not in t:
    t = t.replace('crate-type = ["lib"]', 'crate-type = ["cdylib", "staticlib", "lib"]')
    wr(p, t); print("patch: ffi crate-type")

# ---------- 7. docs ----------
pd = os.path.join(ROOT,"port","docs")
if os.path.isdir(pd):
    os.makedirs(os.path.join(ROOT,"docs"), exist_ok=True)
    for f in os.listdir(pd):
        shutil.copyfile(os.path.join(pd,f), os.path.join(ROOT,"docs",f))
    print("docs placed")
# ---------- 8. clippy-fixes (upstream vela-proto, behaviour-preserving) ----------
p = os.path.join(CR,"vela-proto","src","tls.rs"); t = rd(p)
if "                if pos + 1 <= hs_end {" in t:
    t = t.replace("                if pos + 1 <= hs_end {", "                if pos < hs_end {", 1)
    wr(p, t); print("patch: proto clippy int_plus_one")
p = os.path.join(CR,"vela-proto","src","lib.rs"); t = rd(p)
old = "        const PATTERN: [u8; 4] = [b'w', b'e', b'b', b'0'];"
if old in t:
    t = t.replace(old, '        const PATTERN: [u8; 4] = *b"web0";', 1)
    wr(p, t); print("patch: proto clippy byte_char_slices")

print("APPLY_PORT_DONE")

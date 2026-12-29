# Port inventory — Android -> Windows

| Android function | Where (upstream) | Windows analogue | Status |
|---|---|---|---|
| protect_fd + Network.bindSocket | vela-dpi/src/sys.rs protect_fd_if_needed | sys/windows.rs protect_socket_if_needed (IP_UNICAST_IF + WFP permit by local port) | pushed, CI pending |
| Pre-connect tuning (rcvbuf/sndbuf, TCP_USER_TIMEOUT) | sys.rs apply_pre_connect_unix_tuning | SO_RCVBUF/SO_SNDBUF, TCP_MAXRTMS | pushed, CI pending |
| drop_sack cBPF (SO_ATTACH_FILTER) | sys.rs DROP_SACK_CBPF | WinDivert inbound filter (ADR-03) | planned (next core milestone) |
| Post-connect TCP_WINDOW_CLAMP | sys.rs apply_post_connect_unix_tuning | not needed on Windows + SO_RCVBUF restore | pushed |
| send_chunk_with_low_ttl / disoob | sys.rs (socket2 set_ttl_v4) | works as-is (socket2 cross-platform) | unchanged |
| MSG_OOB | sys.rs send_chunk_with_oob | Winsock send(MSG_OOB) — sys/windows.rs send_oob | pushed |
| vmsplice fake | sys.rs send_fake_chunk_vmsplice_linux | WinDivert injection (ADR-04); upstream low-TTL fallback meanwhile | planned |
| TUN fd pump | tcp_stack.rs start_on_tun_fd | start_on_wintun + windows.rs WintunTun | pushed |
| smoltcp router, MSS<=1140, IPv6 guard | tcp_stack.rs run_tun_packet_router | unchanged | unchanged |
| Smart-DNS 192.0.2.3 / 2001:db8:1111::3 | vela-dns/lib.rs | Wintun adapter DNS = same constants | pushed |
| AWG Noise IKpsk2, I1..I5, STUN cascade | vela-awg/* (pure Rust) | unchanged + windows protector at stun/enroll call sites | pushed |
| JNI boundary (25 exports) | velacore-ffi/lib.rs | windows_abi.rs C ABI (vela_*) | pushed |
| Telegram WS/SOCKS5 (libmirrlyengine.so) | prebuilt, no sources | new crate vela-tg (clean-room) | planned |
| WARP MASQUE (libmasquevpn.so) | prebuilt, no sources | new crate vela-masque (quinn, RFC 9484 + H2 fallback) | planned (priority) |
| VpnService + system proxy | Kotlin vpn/* | src-tauri proxy.rs (winreg + WinINET refresh) | next milestone |
| Kill switch (always-on VPN) | Android system | src-tauri wfp.rs (dynamic session) | next milestone |
| Autostart / tray / Compose UI | Kotlin | tauri-plugin-autostart, tray-icon, React/TS | next milestone |

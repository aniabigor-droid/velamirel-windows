# Vela Mirel for Windows — Architecture & Decision Record

Port of the Android/Android-TV client (upstream: FershAni/VelaMirel, MIT) to Windows 11 x86_64.
The shared Rust core (vela-proto / vela-dns / vela-autopilot and the smoltcp router) is reused
unchanged; only the platform layers are replaced: socket sys-layer, TUN transport, JNI boundary.

## ADR (confirmed by the maintainer)

| ADR | Decision |
|---|---|
| 01 | Packet modification (drop_sack, fake injection, SYN-MSS rewrite) uses WinDivert (LGPL, dynamic link, admin). User-mode WFP is permit/block only; a WFP callout that edits packets requires a kernel driver and is out of scope. |
| 02 | protect_fd analogue = IP_UNICAST_IF (network byte order) / IPV6_UNICAST_IF (host order) uplink bind + explicit bind(:0) -> getsockname -> WFP permit by local port in a DYNAMIC session (filters die with the process). Fail-closed when no physical uplink exists. |
| 03 | Winsock has no TCP_SACK_DISABLED / SO_ATTACH_FILTER. drop_sack semantics will be reproduced by a WinDivert inbound filter (same byte-20/32 NOP,NOP,SACK logic as DROP_SACK_CBPF). Until it lands, the capability flag is reported and low-TTL disorder still works. |
| 04 | vmsplice fake analogue = WinDivert injection (fake at low TTL, ~10 ms later real at TTL 64). Fallback is the upstream send_chunk_with_low_ttl path (existing non-Linux branch, not a stub). |
| 05 | Default routes are installed as /1 pairs (0.0.0.0/1 + 128.0.0.0/1, ::/1 + 8000::/1), store=active, instead of /0 — LAN-safe and crash-safe. |
| 06 | TCP_USER_TIMEOUT -> TCP_MAXRTMS (0x000E, ms). TCP_WINDOW_CLAMP is unnecessary on Windows. |
| 07 | DPI mode runs without elevation (local SOCKS5 + system proxy). WARP / kill switch / WinDivert require UAC; main manifest is asInvoker. |
| 08 | Prebuilt libmirrlyengine.so / libmasquevpn.so are NOT used. Clean-room Rust crates vela-masque (priority) and vela-tg replace them (MIT). |

## Layer map

- rust-core/crates/vela-dpi/src/sys.rs + src/sys/windows.rs — Winsock2 tuning + WFP protect (cfg(windows) additions only; Linux/Android code untouched).
- rust-core/crates/vela-tun/src/windows.rs — Wintun adapter/session pump; start_on_wintun feeds the existing run_tun_packet_router.
- rust-core/crates/vela-awg — AwgSocketProtector native Windows fallback + host registration; protect call sites in stun_burst/enroll gained cfg(windows) branches.
- rust-core/crates/velacore-ffi/src/windows_abi.rs — extern "C" boundary (vela_*), panic-safe.
- src-tauri (next milestone) — system proxy, WFP kill switch, tray, autostart, single-instance.
- src (next milestone) — Tauri 2 + React/TS UI (RU/EN).

## Known limitations (documented, not stubs)

- WFP ALE_AUTH_CONNECT blocks NEW connections only; established flows are not torn down.
- Per-app split tunneling on Windows needs a kernel WFP callout — not implemented.
- vela-masque / vela-tg are in development; vela_start_mode("warp_masque") returns -5 (ERR_MASQUE_PENDING) until the crate lands. Explicit error code, not a silent no-op.
- WinDivert packet-modification module (drop_sack / fake injection / SYN-MSS) is the next core milestone; until then Windows DPI uses the upstream low-TTL/OOB/split paths that work natively on Winsock.

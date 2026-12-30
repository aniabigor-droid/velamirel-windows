# Vela Mirel for Windows

Windows 11 x86_64 port of [FershAni/VelaMirel](https://github.com/FershAni/VelaMirel)
(MIT). The shared Rust core is reused unchanged; only the platform layers are
replaced: Winsock2/WFP socket layer, Wintun TUN transport, C ABI instead of JNI,
and a Tauri 2 + React shell.

## Status

Port in progress - see docs/port-inventory.md for the Android -> Windows map and
docs/test-plan.md for verified results. Modes warp_masque and the Telegram proxy
return explicit pending codes until the clean-room vela-masque / vela-tg crates
land (no silent stubs).

## Requirements

- Windows 11 x86_64 (Windows 10 best-effort)
- DPI mode: no elevation needed (local SOCKS5 + system proxy)
- WARP / kill switch: administrator rights (Wintun driver + WFP)
- wintun.dll (WHQL-signed 0.14.1, WireGuard LLC) next to the executable

## Build

```powershell
rustup target add x86_64-pc-windows-msvc
cd rust-core
cargo test --workspace
cargo build -p velacore-ffi --release   # produces velacore.dll
cd ..\src-tauri
cargo test --lib --no-default-features  # platform tests (proxy / WFP / ABI)
# full app (after the frontend lands):
npm install
npm run tauri build
```

## Layout

- rust-core/ - fork of the upstream Cargo workspace + #[cfg(windows)] layers
- src-tauri/ - Tauri 2 shell: system proxy, WFP kill switch, tray, autostart
- src/ - React/TypeScript frontend (RU/EN)
- port/ + scripts/apply_port.py - CI-assembled Windows layer sources
- docs/ - architecture (ADR-01..08), port inventory, test plan

## License

MIT (upstream license preserved in LICENSE).

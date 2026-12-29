# Test plan (checklist 5.3) — status: PENDING first Windows 11 run

Boxes stay unchecked until executed on a real Windows 11 host / CI runner.

## Automated (CI: build-windows.yml)
- [ ] cargo test --workspace (windows-msvc)
- [ ] linux-regression: cargo test --workspace (ubuntu) — Android/Linux paths intact
- [ ] sys/windows: socket options set; WFP permit created+deleted
- [ ] vela-tun/windows: adapter create / ICMP round-trip / drop (admin, --ignored)
- [ ] windows_abi: lifecycle + AWG conf validation
- [ ] clippy (non-blocking first pass; tighten to -D warnings after baseline is green)

## Manual (Windows 11)
- [ ] DPI without admin; WARP/KS with UAC
- [ ] DPI: provider-blocked YouTube opens
- [ ] Hybrid: DPI + WARP simultaneously
- [ ] WARP AWG: .conf import, curl ifconfig.me shows Cloudflare IP
- [ ] WARP MASQUE: same via HTTP/3 (blocked on vela-masque crate)
- [ ] Smart-DNS via DoH (Resolve-DnsName)
- [ ] Telegram proxy tg:// link (blocked on vela-tg crate)
- [ ] Kill switch: no DNS leak on tunnel drop (dnsleaktest.com)
- [ ] System proxy on/off (Invoke-WebRequest)
- [ ] Autostart after reboot; tray show/hide/menu
- [ ] Invalid .conf rejected with clear error
- [ ] RU/EN localization on all screens
- [ ] Installer: install, Start-menu shortcut, clean uninstall

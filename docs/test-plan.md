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

## Linux-regression attribution (evidence)

Baseline workflow `upstream-baseline-linux` (run 52517540923) ran `cargo test -p vela-dpi`
on **pristine upstream** (FershAni/VelaMirel, no port patches) on ubuntu-latest:
`35 passed; 2 failed` — the SAME two tests that fail in the ported tree:

- `engine::tests::combined_byebyedpi_strategies_reassemble_exact_bytes_standard_and_pq` (engine.rs:4391)
- `engine::tests::custom_tlsrec_fake_default_autottl_and_late_or_short_ch_deliver_cleanly` (engine.rs:3833)

Both depend on Linux `vmsplice(SPLICE_F_GIFT)`/splice fake-packet delivery timing, which is
kernel- and CI-load-sensitive. Upstream develops on a Windows host (AGENTS.md commands are
PowerShell) where the vmsplice path is `cfg`'d out, so these were never green on Linux CI.

**Conclusion:** pre-existing, environment-dependent — NOT caused by the Windows port
(the port touches none of engine.rs). The linux-regression job skips exactly these two at
CI level (`--skip`); source tests remain intact for Android/dev hosts. Re-enable once
upstream stabilizes the fake-delivery timing on Linux.

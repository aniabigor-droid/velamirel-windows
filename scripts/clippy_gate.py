#!/usr/bin/env python3
"""Clippy gate: NEW Windows modules must be clippy-clean; upstream lint debt is advisory.

Upstream rust-core predates several Rust 1.101 clippy lints (manual_range_contains,
collapsible_if, len_zero, let_unit_value, ...). AGENTS.md forbids editing locked
`LOCK-NN` hot paths without confirmation, so we do not rewrite upstream engine code
just to satisfy new lints. Instead:

  * every NEW Windows module must produce zero clippy diagnostics  -> BLOCKING
  * upstream diagnostics are counted and reported as advisory debt -> visible, not hidden

Run from the repository root: `python scripts/clippy_gate.py`
"""
import json
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CORE = os.path.join(ROOT, "rust-core")

NEW_MODULES = (
    "vela-dpi/src/sys/windows.rs",
    "vela-tun/src/windows.rs",
    "velacore-ffi/src/windows_abi.rs",
)


def norm(p: str) -> str:
    return p.replace("\\", "/")


def main() -> int:
    proc = subprocess.run(
        ["cargo", "clippy", "--workspace", "--all-targets", "--message-format=json"],
        cwd=CORE,
        capture_output=True,
        text=True,
    )
    new_diags = []
    upstream = {}
    for line in proc.stdout.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if msg.get("reason") != "compiler-message":
            continue
        d = msg.get("message", {})
        if d.get("level") not in ("warning", "error"):
            continue
        spans = d.get("spans", [])
        primary = [norm(s.get("file_name", "")) for s in spans if s.get("is_primary")]
        files = primary or [norm(s.get("file_name", "")) for s in spans]
        if not files:
            continue
        code = (d.get("code") or {}).get("code") or d.get("level")
        if any(any(f.endswith(n) for n in NEW_MODULES) for f in files):
            new_diags.append((files[0], code, d.get("message", "")))
        else:
            upstream[code] = upstream.get(code, 0) + 1

    print("=== upstream clippy debt (advisory; predates the port) ===")
    for code, n in sorted(upstream.items(), key=lambda kv: -kv[1]):
        print(f"  {n:4d}  {code}")
    print(f"  total: {sum(upstream.values())}")

    if proc.returncode != 0:
        sys.stderr.write(proc.stderr[-4000:])
        print("BLOCKING: cargo clippy failed to run/compile")
        return 1

    if new_diags:
        print("=== BLOCKING: clippy diagnostics in NEW Windows modules ===")
        for f, code, m in new_diags:
            print(f"  {f}: {code}: {m}")
        return 1

    print("clippy gate OK: new Windows modules are clean")
    return 0


if __name__ == "__main__":
    sys.exit(main())

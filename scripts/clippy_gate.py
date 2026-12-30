#!/usr/bin/env python3
"""Clippy gate: NEW Windows modules must be clippy-clean; upstream debt is advisory.

Upstream rust-core predates several Rust 1.101 lints. AGENTS.md forbids rewriting
locked LOCK-NN hot paths without confirmation, so upstream diagnostics are counted
and reported, while every NEW Windows module must produce zero diagnostics.

Diagnostics are printed in rendered form so a failure is never "blind".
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


def norm(p):
    return p.replace("\\", "/")


def main():
    proc = subprocess.run(
        ["cargo", "clippy", "--workspace", "--all-targets", "--message-format=json"],
        cwd=CORE, capture_output=True, text=True,
    )
    new_diags, hard_errors, upstream = [], [], {}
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
        level = d.get("level")
        if level not in ("warning", "error"):
            continue
        spans = d.get("spans", [])
        primary = [norm(s.get("file_name", "")) for s in spans if s.get("is_primary")]
        files = primary or [norm(s.get("file_name", "")) for s in spans]
        if not files:
            continue
        code = (d.get("code") or {}).get("code") or level
        rendered = d.get("rendered") or d.get("message", "")
        if level == "error":
            hard_errors.append(rendered)
        if any(any(fn.endswith(n) for n in NEW_MODULES) for fn in files):
            new_diags.append((files[0], code, rendered))
        else:
            upstream[code] = upstream.get(code, 0) + 1

    print("=== upstream clippy debt (advisory; predates the port) ===")
    for code, n in sorted(upstream.items(), key=lambda kv: -kv[1]):
        print(f"  {n:4d}  {code}")
    print(f"  total: {sum(upstream.values())}")

    if new_diags:
        print("=== BLOCKING: clippy diagnostics in NEW Windows modules ===")
        for fn, code, rendered in new_diags:
            print(f"--- {fn}: {code}")
            print(rendered)
        return 1

    if proc.returncode != 0 or hard_errors:
        print("=== BLOCKING: clippy failed to compile ===")
        for r in hard_errors:
            print(r)
        sys.stderr.write(proc.stderr[-4000:])
        return 1

    print("clippy gate OK: new Windows modules are clean")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Cross-platform headless CLI smoke test for clipx-app (Windows and Linux).

Verifies that `--version`, `-V`, `--help`, and `-h` exit cleanly without
initializing a graphical window or crashing. On Linux, optionally enforces
the maximum allowed GLIBC symbol version via `readelf -V`.
"""
from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path


def minimal_env() -> dict[str, str]:
    if sys.platform == "win32":
        keep = ("SYSTEMROOT", "WINDIR", "COMSPEC", "PATHEXT", "PATH", "TEMP", "TMP")
        return {k: os.environ[k] for k in keep if k in os.environ}
    return {"PATH": "/usr/local/bin:/usr/bin:/bin"}


def parse_version_tuple(raw: str) -> tuple[int, ...]:
    return tuple(int(part) for part in raw.split("."))


def run_flag(exe: Path, flag: str, expected_substr: str) -> None:
    proc = subprocess.run(
        [str(exe), flag],
        env=minimal_env(),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=15,
        check=False,
    )
    if proc.returncode != 0:
        raise RuntimeError(
            f"{exe.name} {flag} exited with code {proc.returncode}\n"
            f"stdout: {proc.stdout}\nstderr: {proc.stderr}"
        )
    if expected_substr not in proc.stdout:
        raise RuntimeError(
            f"{exe.name} {flag} output did not contain {expected_substr!r}\n"
            f"stdout: {proc.stdout}\nstderr: {proc.stderr}"
        )
    print(f"OK {exe.name} {flag}: {proc.stdout.splitlines()[0]}")


def check_glibc_baseline(exe: Path, max_glibc: str) -> None:
    if not sys.platform.startswith("linux"):
        return
    out = subprocess.check_output(
        ["readelf", "-V", str(exe)],
        text=True,
        errors="replace",
        env={**os.environ, "LC_ALL": "C"},
    )
    vers = sorted(
        {m.group(1) for m in re.finditer(r"GLIBC_(\d+(?:\.\d+)*)", out)},
        key=parse_version_tuple,
    )
    if not vers:
        print("Max GLIBC required: none")
        return
    highest = vers[-1]
    print(f"Max GLIBC required: {highest}")
    if parse_version_tuple(highest) > parse_version_tuple(max_glibc):
        raise RuntimeError(f"{exe.name} requires GLIBC_{highest} (> {max_glibc})")


def main() -> int:
    parser = argparse.ArgumentParser(description="Headless CLI smoke test for clipx-app")
    parser.add_argument("binary", type=Path, help="Path to clipx-app executable")
    parser.add_argument(
        "--max-glibc",
        default=None,
        help="Maximum allowed GLIBC version (checked on Linux only, e.g. 2.39)",
    )
    args = parser.parse_args()

    exe = args.binary.resolve()
    if not exe.is_file():
        print(f"ERROR: executable not found: {exe}", file=sys.stderr)
        return 1

    try:
        for flag in ("--version", "-V"):
            run_flag(exe, flag, "ClipX v")
        for flag in ("--help", "-h"):
            run_flag(exe, flag, "Usage:")
        if args.max_glibc is not None:
            check_glibc_baseline(exe, args.max_glibc)
    except Exception as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

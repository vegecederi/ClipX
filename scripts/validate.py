#!/usr/bin/env python3
"""Cross-platform local pre-commit validation aligned with ClipX GitHub Actions CI.

Runs seamlessly on Linux and Windows using Python 3 stdlib + Cargo.
Never suppresses failures or modifies repository state.

Usage:
    python3 scripts/validate.py
    python3 scripts/validate.py --quick            # skip cargo test & CLI smoke build
    python3 scripts/validate.py --require-deny     # fail if cargo-deny is missing
    python3 scripts/validate.py --max-glibc 2.39   # enforce Ubuntu 24.04 glibc ceiling on Linux
"""
from __future__ import annotations

import argparse
import os
import py_compile
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WINDOWS_CROSS_TARGET = "x86_64-pc-windows-gnu"
# Crates that compile/clippy cleanly on Linux -> x86_64-pc-windows-gnu without mingw-gcc.
WINDOWS_CROSS_CRATES = (
    "clipx-core",
    "clipx-platform",
    "clipx-media",
    "clipx-converter",
    "clipx-compressor",
    "clipx-trimmer",
    "clipx-api",
    "clipx-operations",
)
SHA_PIN_RE = re.compile(r"^\s*-?\s*uses:\s*([^@\s]+)@([0-9a-f]{40})\b")
USES_RE = re.compile(r"^\s*-?\s*uses:\s*(\S+)")


def run_step(label: str, cmd: list[str], *, env: dict[str, str] | None = None) -> None:
    print(f"\n==> {label}")
    print(f"    $ {' '.join(cmd)}")
    proc = subprocess.run(cmd, cwd=ROOT, env=env, check=False)
    if proc.returncode != 0:
        raise RuntimeError(f"{label} failed with exit code {proc.returncode}")


def validate_workflows() -> None:
    print("\n==> Validate GitHub Actions workflow YAML files")
    wf_dir = ROOT / ".github" / "workflows"
    files = sorted(wf_dir.glob("*.yml")) + sorted(wf_dir.glob("*.yaml"))
    if not files:
        raise RuntimeError("No workflow files found in .github/workflows")

    try:
        import yaml  # type: ignore
    except ImportError:
        yaml = None

    for wf in files:
        text = wf.read_text(encoding="utf-8")
        if not text.strip():
            raise RuntimeError(f"Workflow file is empty: {wf.relative_to(ROOT)}")
        if "\t" in text:
            raise RuntimeError(f"Workflow file contains tab characters: {wf.relative_to(ROOT)}")
        if yaml is not None:
            parsed = yaml.safe_load(text)
            if not isinstance(parsed, dict) or "jobs" not in parsed:
                raise RuntimeError(f"Workflow missing top-level 'jobs' map: {wf.relative_to(ROOT)}")
        else:
            has_on = False
            has_jobs = False
            for line in text.splitlines():
                if line.startswith("on:"):
                    has_on = True
                if line.startswith("jobs:"):
                    has_jobs = True
            if not (has_on and has_jobs):
                raise RuntimeError(
                    f"Workflow missing top-level 'on:' or 'jobs:': {wf.relative_to(ROOT)}"
                )
        for lineno, line in enumerate(text.splitlines(), 1):
            stripped = line.lstrip()
            if stripped.startswith("#"):
                continue
            m = USES_RE.match(line)
            if not m:
                continue
            ref = m.group(1)
            if ref.startswith("./"):
                continue
            if not SHA_PIN_RE.match(line):
                raise RuntimeError(
                    f"Action not pinned to a 40-char SHA in {wf.relative_to(ROOT)}:{lineno}: {ref}"
                )
        print(f"    OK {wf.relative_to(ROOT)}")

    if yaml is None:
        print("    NOTE: PyYAML not installed; ran strict stdlib YAML + SHA-pin checks.")


def validate_python_scripts() -> None:
    print("\n==> Syntax check Python scripts")
    scripts = sorted((ROOT / "scripts").glob("*.py"))
    for script in scripts:
        py_compile.compile(str(script), doraise=True)
        print(f"    OK {script.relative_to(ROOT)}")


def validate_shell_scripts() -> None:
    print("\n==> Syntax check Bash packaging/helper scripts")
    bash = shutil.which("bash")
    if bash is None:
        print("    SKIP: bash not available on this platform.")
        return
    # Avoid invoking WSL's system32 bash stub on Windows when running outside Git Bash.
    if sys.platform == "win32" and "system32" in bash.lower():
        print("    SKIP: only System32 WSL bash found on Windows.")
        return
    targets = sorted((ROOT / "scripts").glob("*.sh")) + sorted(
        (ROOT / "packaging" / "linux").glob("*.sh")
    )
    for script in targets:
        proc = subprocess.run([bash, "-n", str(script)], cwd=ROOT, check=False)
        if proc.returncode != 0:
            raise RuntimeError(f"bash -n failed for {script.relative_to(ROOT)}")
        print(f"    OK {script.relative_to(ROOT)}")


def installed_rust_targets() -> set[str]:
    rustup = shutil.which("rustup")
    if rustup is None:
        return set()
    proc = subprocess.run(
        [rustup, "target", "list", "--installed"],
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode != 0:
        return set()
    return {line.strip() for line in proc.stdout.splitlines() if line.strip()}


def run_cargo_deny(require_deny: bool) -> str:
    cargo_deny = shutil.which("cargo-deny")
    if cargo_deny is not None:
        run_step(
            "Security audit (cargo-deny)",
            [cargo_deny, "--locked", "check", "advisories", "bans", "sources"],
        )
        return "passed"
    msg = "SKIP: cargo-deny not installed locally (CI runs scripts/dependency-audit.sh)."
    print(f"\n==> Security audit (cargo-deny)\n    {msg}")
    if require_deny:
        raise RuntimeError(msg)
    return "skipped"


def run_windows_cross_checks(skip_cross: bool) -> str:
    if sys.platform == "win32":
        return "native"
    if skip_cross:
        print("\n==> Windows cross-platform clippy check\n    SKIP: --skip-cross requested.")
        return "skipped"
    if WINDOWS_CROSS_TARGET not in installed_rust_targets():
        print(
            f"\n==> Windows cross-platform clippy check\n"
            f"    SKIP: Rust target {WINDOWS_CROSS_TARGET} not installed "
            f"(CI Windows runner remains authoritative)."
        )
        return "skipped"
    for crate in WINDOWS_CROSS_CRATES:
        run_step(
            f"Windows cross-clippy ({crate} -> {WINDOWS_CROSS_TARGET})",
            [
                "cargo",
                "clippy",
                "-p",
                crate,
                "--target",
                WINDOWS_CROSS_TARGET,
                "--locked",
                "--",
                "-D",
                "warnings",
            ],
        )
    print(
        "    NOTE: Pure-Rust crates verified for Windows target only. "
        "Native Windows CI remains authoritative for clipx-storage, clipx-downloader, "
        "clipx-updater, clipx-ui, and clipx-app."
    )
    return "partial"


def main() -> int:
    parser = argparse.ArgumentParser(description="ClipX cross-platform pre-commit validation")
    parser.add_argument("--quick", action="store_true", help="Skip cargo test and CLI smoke test")
    parser.add_argument("--require-deny", action="store_true", help="Fail if cargo-deny is absent")
    parser.add_argument("--skip-cross", action="store_true", help="Skip Windows cross-clippy on Linux")
    parser.add_argument(
        "--max-glibc",
        default=None,
        help="Optional max GLIBC version for Linux CLI smoke test (CI enforces 2.39 on Ubuntu 24.04)",
    )
    args = parser.parse_args()

    try:
        run_step("Format check", ["cargo", "fmt", "--all", "--check"])
        run_step("Check workspace (all targets)", ["cargo", "check", "--workspace", "--all-targets", "--locked"])
        run_step(
            "Clippy (all targets, warnings denied)",
            ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
        )
        if not args.quick:
            run_step("Test workspace", ["cargo", "test", "--workspace", "--locked"])
        deny_state = run_cargo_deny(args.require_deny)
        validate_workflows()
        validate_python_scripts()
        validate_shell_scripts()
        run_step(
            "Test release provenance policy",
            [sys.executable, "-m", "unittest", "discover", "-s", "scripts", "-p", "test_release_assets.py"],
        )
        if not args.quick:
            run_step("Build clipx-app binary", ["cargo", "build", "--bin", "clipx-app", "--locked"])
            exe = ROOT / "target" / "debug" / ("clipx-app.exe" if sys.platform == "win32" else "clipx-app")
            smoke_cmd = [sys.executable, "scripts/smoke-cli.py", str(exe)]
            if sys.platform.startswith("linux") and args.max_glibc:
                smoke_cmd.extend(["--max-glibc", args.max_glibc])
            run_step("Smoke test headless CLI flags", smoke_cmd)
        cross_state = run_windows_cross_checks(args.skip_cross)
    except Exception as exc:
        print(f"\nVALIDATION FAILED: {exc}", file=sys.stderr)
        return 1

    print("\nVALIDATION SUCCEEDED")
    print(f"    Host platform : {sys.platform}")
    print(f"    cargo-deny    : {deny_state}")
    print(f"    Windows check : {cross_state}")
    if sys.platform != "win32":
        print("    Reminder      : Native Windows CI is still required for full Windows confirmation.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

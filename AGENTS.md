# ClipX Development Guidelines

Rules for every contributor and AI agent working in this repository.

## 1. Cross-Platform First (Linux & Windows)
- Always consider both **Linux (x86_64)** and **Windows (x86_64)** when writing or modifying code.
- Gate OS-only dependencies in `Cargo.toml` under `[target.'cfg(unix)'.dependencies]`, `[target.'cfg(target_os = "linux")'.dependencies]`, or `[target.'cfg(windows)'.dependencies]` so other targets never emit `unused_dependencies` warnings.
- Remember `OsStrExt` differences: use `encode_wide()` on Windows `OsStr` (not `encode_utf16()`), and `as_bytes()` on Unix `OsStr`.
- Keep all `#[cfg(target_os = "windows")]` and `#[cfg(target_os = "linux")]` blocks free of Clippy warnings (e.g. `type_complexity`, unused imports, dead code).
- Handle Unicode paths, spaces, disconnected external volumes, and differing path separators safely.

## 2. Crate Boundaries & Workspace Impact
Crates live under `crates/<group>/`:
- `core/`: `clipx-core`, `clipx-storage`
- `platform/`: `clipx-platform`, `clipx-updater`
- `media/`: `clipx-media`, `clipx-downloader`, `clipx-converter`, `clipx-compressor`, `clipx-trimmer`, `clipx-operations`
- `integrations/`: `clipx-ai`, `clipx-api`, `clipx-native-host`
- `ui/`: `clipx-ui`, `clipx-app`

- `clipx-platform`: OS integration, processes, volumes/disk space, writability checks, clipboard, tray, DWM borders.
- `clipx-core`: data models, Settings, Download Profiles, centralized destination resolution, Theme Engine, i18n.
- `clipx-storage`: SQLite/TOML persistence and deduplicated managed storage accounting.
- `clipx-media`: FFmpeg/FFprobe metadata & progress parsing.
- `clipx-downloader`: yt-dlp execution and destination validation before transfer.
- `clipx-converter` / `clipx-compressor`: dedicated conversion and compression engines.
- `clipx-ui`: GPUI presentation, shared components (`media_slot`, `widgets`, `panel`, `design`), and async UI orchestration.
- Keep heavy I/O and filesystem scans off the UI render thread.
- Keep `en-US` and `pt-BR` Fluent locale files in complete key and variable parity.

## 3. Validation Before Finishing
Run the unified cross-platform validator before committing:

```bash
python3 scripts/validate.py
```

This runs:
- `cargo fmt --all --check`
- `cargo check --workspace --all-targets --locked`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`
- `cargo-deny --locked check advisories bans sources` (when installed; mandatory in CI)
- Workflow YAML and action SHA-pin checks
- Python (`py_compile`) and Bash (`bash -n`) script syntax checks
- Release provenance unit tests (`scripts/test_release_assets.py`)
- Headless CLI smoke tests (`--version`, `-V`, `--help`, `-h`; enforced with `--max-glibc 2.39` in Ubuntu 24.04 CI, optional locally via `python3 scripts/validate.py --max-glibc 2.39`)
- On Linux when `x86_64-pc-windows-gnu` is installed: `cargo clippy -- -D warnings` across pure-Rust Windows-cross-checkable crates (`clipx-core`, `clipx-platform`, `clipx-media`, `clipx-converter`, `clipx-compressor`).

## 4. Regression Prevention & Packaging
- Whenever fixing a bug, add a focused regression test covering the root cause.
- Check whether changes affect `Cargo.lock`, `.github/workflows/*.yml`, `packaging/linux/build-appimage.sh`, or `packaging/windows/clipx.iss`.
- Never use `continue-on-error` to hide failures, never disable/weaken tests, never drop security or provenance checks, and always keep GitHub Actions pinned to full 40-character commit SHAs.
- Do not modify `/extension/` into official release packaging or CI builds while experimental.

## 5. Honest Verification Reporting
- Explicitly state which platforms were **actually validated** locally.
- Linux compilation does **not** prove Windows compatibility — native Windows CI remains authoritative for full Windows validation (especially `clipx-storage`, `clipx-downloader`, `clipx-updater`, `clipx-ui`, and `clipx-app`).
- Explicitly list checks that could not be run (e.g. GUI visual verification on headless Linux, `cargo-deny` if absent, physical external drives, Windows DWM rendering) and why.
- Never claim CI passed without concrete evidence from a completed workflow run.

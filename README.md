<p align="center">
  <img src="assets/full.svg" alt="ClipX" width="220">
</p>

<p align="center">
  A modern, lightweight desktop media download manager built with Rust, GPUI, and yt-dlp.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-v26.1%20Alpha-355ece?style=flat-square" alt="Version">
  <img src="https://img.shields.io/badge/rust-2024-000000?style=flat-square" alt="Rust">
  <img src="https://img.shields.io/badge/UI-GPUI-7864df?style=flat-square" alt="GPUI">
  <img src="https://img.shields.io/badge/engine-yt--dlp-35c49a?style=flat-square" alt="yt-dlp">
</p>

## Features

- Smart Download from clipboard with default preferences and Custom Download for manual format/quality selection
- Queue management with concurrency limits, pause/resume, and automatic media categorization (Video, Audio, Playlists, Other)
- Integrated diagnostic Terminal displaying live `yt-dlp` and `FFmpeg` output with credential redaction
- Technical media metadata inspection via `FFprobe`, custom accent colors, light/dark themes, and configurable status bar
- Background execution with system tray integration and single-instance protection
- Internationalization powered by Project Fluent (`en-US` and `pt-BR`)

## Built With

- **Rust** — core application and concurrency
- **GPUI & gpui-component** — GPU-accelerated single-window desktop interface
- **yt-dlp** — media extraction and downloading
- **FFmpeg & FFprobe** — muxing, conversion, and metadata inspection
- **Tokio** — asynchronous process I/O
- **SQLite (`rusqlite`)** — persistent history and settings
- **Project Fluent (`fluent-bundle`)** — localization

## Building

Requires a Rust toolchain, `yt-dlp`, `ffmpeg`, `ffprobe`, and Vulkan/Wayland/X11 development libraries on Linux.

```bash
cargo build --workspace --locked
cargo run --locked
```

To install the desktop entry and application icon (`assets/clipx.svg`) for GNOME/Linux:

```bash
./scripts/install-desktop.sh
```

## Verification

```bash
cargo fmt --all --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

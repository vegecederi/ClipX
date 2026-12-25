<p align="center">
  <a name="clipx-logo" href="#clipx-logo"><img src="assets/icons/app/full.svg" alt="ClipX" width="220"></a>
</p>

<p align="center">
  A modern, lightweight desktop media download manager built with Rust, GPUI, and yt-dlp.
</p>

<p align="center">
  <a name="clipx-badges" href="#clipx-badges">
    <img src="https://img.shields.io/badge/Version-v26.3-355ece?style=flat-square" alt="Version v26.3" height="20">
    <img src="https://img.shields.io/badge/Platforms-Windows%20%7C%20Linux-64748b?style=flat-square" alt="Platforms: Windows and Linux" height="20">
    <img src="https://img.shields.io/badge/Rust-2024-000000?style=flat-square" alt="Rust 2024" height="20">
    <img src="https://img.shields.io/badge/UI-GPUI-7864df?style=flat-square" alt="UI: GPUI" height="20">
    <img src="https://img.shields.io/badge/Engine-yt--dlp-35c49a?style=flat-square" alt="Engine: yt-dlp" height="20">
    <img src="https://img.shields.io/badge/License-MIT-4b5563?style=flat-square" alt="License: MIT" height="20">
  </a>
</p>

<p align="center">
  <a name="clipx-preview" href="#clipx-preview"><img src="docs/media/preview.png" alt="ClipX preview" width="780"></a>
</p>

## Download

Pre-built x86_64 binaries for **ClipX 26.3** (including bundled `yt-dlp`, `FFmpeg`, `FFprobe`, and `Deno`) are available on the [GitHub Releases](https://github.com/vegecederi/ClipX/releases/tag/v26.3) page:

- **Windows (x64 Installer):** [ClipX-26.3-windows-x64-setup.exe](https://github.com/vegecederi/ClipX/releases/download/v26.3/ClipX-26.3-windows-x64-setup.exe)
- **Linux (x86_64 AppImage):** [ClipX-26.3-linux-x86_64.AppImage](https://github.com/vegecederi/ClipX/releases/download/v26.3/ClipX-26.3-linux-x86_64.AppImage)
- **Checksums:** [SHA256SUMS.txt](https://github.com/vegecederi/ClipX/releases/download/v26.3/SHA256SUMS.txt)

See the [installer integrity and provenance verification, SBOM and secure distribution procedure](docs/release-security.md).

## Features

- Smart Download from clipboard with default preferences and Custom Download for manual format/quality selection
- Queue management with concurrency limits, pause/resume, and automatic media categorization (Video, Audio, Playlists, Other)
- Integrated diagnostic Terminal displaying live `yt-dlp` and `FFmpeg` output with credential redaction
- Technical media metadata inspection via `FFprobe`, custom accent colors, light/dark themes, and configurable status bar
- Background execution with system tray integration and single-instance protection
- Media converter with FFprobe for metadata fetching and FFmpeg for processing.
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

To install the desktop entry and application icon (`assets/icons/app/clipx.svg`) for GNOME/Linux:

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

## Rustyard

ClipX is listed on Rustyard.

<p align="center">
  <a href="https://rustyard.store/apps/clipx/"><img src="https://rustyard.store/badge.svg" alt="Listed on Rustyard"></a>
</p>

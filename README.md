<div align="center">
  <img src="assets/icons/app/full.svg" alt="ClipX" width="240">

  <p><strong>Download, convert, and compress media. All in one place.</strong></p>

  <p>A free, open-source and lightweight media toolbox for Windows and Linux.</p>

  <p>
    <a href="https://github.com/vegecederi/ClipX/releases/latest">
      <img src="https://img.shields.io/badge/Download_ClipX-v26.4-355ece?style=for-the-badge&logo=github&logoColor=white" alt="Download ClipX v26.4" height="36">
    </a>
  </p>

  <p>
    <a href="https://rustyard.store/apps/clipx/">
      <img src="https://rustyard.store/badge.svg" alt="Listed on Rustyard" height="24">
    </a>
  </p>

  <p>
    <a href="https://github.com/vegecederi/ClipX/releases/latest"><img src="https://img.shields.io/github/v/release/vegecederi/ClipX?style=flat-square&label=Release&color=355ece" alt="Latest release" height="20"></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-4b5563?style=flat-square" alt="License: MIT" height="20"></a>
    <img src="https://img.shields.io/badge/Rust-2024-1f2937?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024" height="20">
    <img src="https://img.shields.io/badge/UI-GPUI-7864df?style=flat-square" alt="UI: GPUI" height="20">
    <a href="https://github.com/vegecederi/ClipX/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/vegecederi/ClipX/ci.yml?branch=main&style=flat-square&label=Build" alt="Build status" height="20"></a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/Windows-x86__64-0078d4?style=flat-square&logo=windows&logoColor=white" alt="Windows x86_64" height="20">
    <img src="https://img.shields.io/badge/Linux-x86__64-35c49a?style=flat-square&logo=linux&logoColor=white" alt="Linux x86_64" height="20">
  </p>

  <p>
    <a href="#download--installation">Download</a> &middot;
    <a href="#features">Features</a> &middot;
    <a href="#getting-started">Getting started</a> &middot;
    <a href="#screenshots">Screenshots</a> &middot;
    <a href="#supported-platforms">Supported platforms</a> &middot;
    <a href="#build-from-source">Build from source</a>
  </p>
</div>

> **Screenshot notice:** Fresh v26.4 screenshots showing the updated interface with active media, thumbnails, and the Converter/Compressor views are pending capture. The older `docs/media/preview.png` image from v26.3 is intentionally not shown here because it no longer matches the current interface.

---

## Features

### Download

- Download videos and audio from supported websites (including YouTube, YouTube Music, Instagram, X, TikTok, Facebook, Twitch, Reddit, Vimeo, SoundCloud, and Dailymotion).
- Download individual media items or playlists with selectable entries.
- Download multiple URLs at once with **Batch Download**.
- Save and reuse **Smart Download profiles** (`Best quality`, `High quality`, `Balanced`, `Data saver`, `Music`, `Lossless audio`, or your own custom profiles).
- Customize output formats, resolution limits, frame rate, codecs, bitrate, subtitles, metadata, thumbnails, and chapters.
- Run multiple downloads concurrently and manage queue priorities (`High`, `Normal`, `Low`).
- Automatic retry support for transient network errors.

### Media tools

- Convert local video, audio, and animated image files (`MP4`, `MKV`, `WebM`, `MOV`, `AVI`, `MP3`, `WAV`, `FLAC`, `AAC`, `OGG`, `Opus`, `GIF`, `WebP`).
- Compress local videos, audio files, and images to reduce file size.
- Adjust output settings individually or apply shared settings across multiple files.
- Process multiple local files in parallel with live progress and cancellation.

### Library

- Automatically organize downloaded media by category (`Video`, `Audio`, `Playlists`, `Other`) or into custom profile folders.
- Browse completed downloads and full download history.
- Search and filter media across tabs.
- Detect files that were moved or deleted from disk.
- Open files or their containing folders directly from ClipX, and rename items safely on disk.

### Personalization

- 8 built-in themes (`Default Dark`, `Default Light`, `Catppuccin Latte`, `Catppuccin Mocha`, `Nord`, `Gruvbox Dark`, `Gruvbox Light`, `Tokyo Night`) with smooth circular reveal transitions.
- Custom hex accent color.
- Configurable primary and secondary interface fonts.
- Granular visibility controls for media metadata and media type icons.
- Collapsible sidebar and customizable status bar layout.
- Reduced motion accessibility option.

### Desktop integration

- Native operating system notifications for downloads, conversions, compressions, and errors.
- System tray integration with quick actions and Minimize on Close.
- Automatic update checks with signature and checksum verification.
- Keyboard shortcuts across main and secondary windows.
- Available in English (`en-US`) and Brazilian Portuguese (`pt-BR`).

---

## Download & Installation

Pre-built **ClipX v26.4** packages bundle `yt-dlp`, `FFmpeg`, `FFprobe`, and `Deno` so you can start right away without installing extra tools.

| Operating system | Architecture | Package format | Download |
| --- | --- | --- | --- |
| Windows | `x86_64` | Installer (`.exe`) | [ClipX-26.4-windows-x64-setup.exe](https://github.com/vegecederi/ClipX/releases/download/v26.4/ClipX-26.4-windows-x64-setup.exe) |
| Linux | `x86_64` | AppImage (`.AppImage`) | [ClipX-26.4-linux-x86_64.AppImage](https://github.com/vegecederi/ClipX/releases/download/v26.4/ClipX-26.4-linux-x86_64.AppImage) |

Checksums are published alongside each release in [SHA256SUMS.txt](https://github.com/vegecederi/ClipX/releases/download/v26.4/SHA256SUMS.txt). You can browse all versions on the [GitHub Releases](https://github.com/vegecederi/ClipX/releases) page.

### Windows

1. Download `ClipX-26.4-windows-x64-setup.exe` from the table above.
2. Run the installer and follow the setup wizard.
3. Launch **ClipX** from the Start menu or desktop shortcut.

### Linux

1. Download `ClipX-26.4-linux-x86_64.AppImage` from the table above.
2. Make the file executable and launch it:

```bash
chmod +x ClipX-26.4-linux-x86_64.AppImage
./ClipX-26.4-linux-x86_64.AppImage
```

The AppImage is built on Ubuntu 24.04 (`glibc 2.39` baseline) for broad Linux desktop compatibility.

### Rustyard

If you use the [Rustyard](https://rustyard.store/apps/clipx/) package manager or desktop store, you can install ClipX with:

```bash
rustyard install clipx
```

---

## Getting Started

### Smart Download

1. Copy a supported media URL to your clipboard.
2. Click **New download** (or press `Ctrl+N`).
3. Select **Smart**, paste the link, and pick a download profile from the dropdown (click **Manage profiles** to create or customize profiles).
4. Click **Download** to inspect the media and start downloading automatically with your selected profile.

### Custom Download

1. Click **New download** and select **Custom** (or choose **Custom download** from the chevron menu).
2. Paste a link and click **Continue**.
3. Choose the media type, source quality, output format, subtitles, playlist items (when applicable), filename, and destination folder.
4. Review your choices and click **Download**.

### Batch Download

1. Click **New download** and select **Batch** (or choose **Batch download** from the chevron menu).
2. Paste one URL per line, then click **Continue**.
3. Apply global settings or override individual items, review the summary, and start the batch.

### Converter & Compressor

1. Open **Converter** or **Compressor** under **Tools** in the sidebar.
2. Drag and drop local files or click **Add files**.
3. Configure your output format, quality, or compression target and destination folder.
4. Start processing and open or manage finished files right from the list.

---

## Screenshots

Updated v26.4 screenshots are pending for the following views:

- **Main window** (active downloads and completed items with thumbnails)
- **Unified Download Window** (`Smart`, `Custom`, and `Batch` modes)
- **Smart Download Profiles** (standalone profile manager window)
- **Settings** (grouped layout with expandable categories and Scroll Spy)
- **Converter** (local media conversion queue)
- **Compressor** (local media compression queue)
- **Theme Engine** (light, dark, and built-in themes)

Once captured from a v26.4 desktop build, place them under `docs/media/` and reference them here as non-clickable images.

---

## Supported Platforms

| Platform | Architecture | Format | Status |
| --- | --- | --- | --- |
| Windows 10/11 | `x86_64` | Inno Setup installer (`.exe`) | Officially supported |
| Linux (Ubuntu 24.04 / glibc 2.39+) | `x86_64` | AppImage (`.AppImage`) | Officially supported |
| macOS | — | — | Not currently supported |
| Windows / Linux | `ARM64` | — | Not currently supported |

Only `x86_64` Windows and Linux builds are officially distributed and validated in CI.

---

## Technical Information

ClipX is built with:

- **Rust** — application core, concurrency, and process supervision
- **GPUI & gpui-component** — GPU-accelerated desktop interface
- **yt-dlp** — media metadata extraction and downloading
- **FFmpeg & FFprobe** — muxing, audio extraction, conversion, compression, and technical metadata inspection
- **Deno** — JavaScript runtime used by `yt-dlp` when required by supported sites
- **SQLite (`rusqlite`)** — persistent library and history storage
- **Tokio** — asynchronous I/O and worker orchestration
- **Project Fluent** — localization (`en-US` and `pt-BR`)

<details>
<summary><strong>Security, Integrity &amp; CLI Flags</strong></summary>

- Official releases publish SHA-256 checksums (`SHA256SUMS.txt`), CycloneDX SBOMs (`*.cdx.json`), and GitHub Actions Sigstore provenance attestations.
- The built-in Auto Updater verifies release checksums and provenance before replacing binaries.
- See the [release security and verification guide](docs/security/release-security.md) for full verification steps.
- Headless CLI flags are available without initializing the graphical interface:

```bash
clipx-app --version   # Prints: ClipX v26.4 (26.4.0)
clipx-app --help      # Prints CLI usage information
```

</details>

<details>
<summary><strong>Keyboard Shortcuts</strong></summary>

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | Open New download |
| `Ctrl+B` | Collapse or expand sidebar |
| `Ctrl+F` | Search current view |
| `Ctrl+,` | Open Settings |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Switch between sidebar pages |
| `Up` / `Down` | Select previous / next item |
| `Enter` | Open selected completed item |
| `Alt+Enter` | Show item properties |
| `F2` | Rename selected item |
| `Delete` | Delete selected item (with confirmation) |
| `Ctrl+C` | Copy selected item URL |
| `Ctrl+A` | Select all visible items |
| `Esc` | Dismiss active dialog, search, or secondary window |

</details>

---

## Build from Source

### Prerequisites

- Stable [Rust toolchain](https://rustup.rs/) (edition 2024)
- Runtime tools (if running outside an official bundle): `yt-dlp`, `ffmpeg`, `ffprobe`, and optionally `deno`

### Linux System Dependencies

On Ubuntu 24.04 / Debian-based distributions:

```bash
sudo apt-get update
sudo apt-get install -y \
  pkg-config libfontconfig1-dev libfreetype6-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libx11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libssl-dev libvulkan-dev libasound2-dev libdbus-1-dev
```

### Build & Run

```bash
git clone https://github.com/vegecederi/ClipX.git
cd ClipX

cargo build --workspace --locked
cargo run --locked
```

Optional: install the desktop entry and application icon (`assets/icons/app/clipx.svg`) on Linux:

```bash
./scripts/install-desktop.sh
```

### Development Checks & Tests

```bash
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

---

## Project & Credits

- **License:** ClipX is released under the [MIT License](LICENSE).
- **Contributing:** Issues and pull requests are welcome on [GitHub](https://github.com/vegecederi/ClipX). Please run the development checks above before opening a pull request.
- **Security:** Review the [release security and verification guide](docs/security/release-security.md) for artifact verification and supply-chain details.
- **Acknowledgements & Third-Party Projects:** ClipX relies on open-source software and assets including `yt-dlp`, `yt-dlp-ejs`, `FFmpeg`, `FFprobe`, `GPUI`, `gpui-component`, `Tokio`, `SQLite`, `Project Fluent`, `rPGP`, `Lucide Icons`, `JetBrains Mono`, and `Adwaita Mono`. Full notices are listed in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

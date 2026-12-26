<div align="center">
  <img src="docs/media/banner.svg" alt="ClipX — Your media. Your way." width="100%">

  <p>
    <strong>Everything you need to download, convert and compress media.</strong><br>
    Free forever. No subscriptions. No paywalls.
  </p>

  <p>
    <a href="https://github.com/vegecederi/ClipX/releases/latest">
      <img src="docs/media/download-button.svg" alt="Download ClipX" width="212">
    </a>
  </p>

  <p>
    <a href="https://github.com/vegecederi/ClipX/releases/latest"><img src="https://img.shields.io/github/v/release/vegecederi/ClipX?style=flat-square&label=Latest%20release&color=355ece" alt="Latest release" height="20"></a>
    <img src="https://img.shields.io/badge/Windows-x86__64-0078d4?style=flat-square&logo=windows&logoColor=white" alt="Windows x86_64" height="20">
    <img src="https://img.shields.io/badge/Linux-x86__64-35c49a?style=flat-square&logo=linux&logoColor=white" alt="Linux x86_64" height="20">
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-4b5563?style=flat-square" alt="MIT License" height="20"></a>
  </p>

  <p>
    <sub>New release available: <a href="https://github.com/vegecederi/ClipX/releases/tag/v26.4.1"><strong>ClipX v26.4.1</strong></a>
    </sub>
  </p>

  <p>
    <a href="https://rustyard.store/apps/clipx/">
      <img src="https://rustyard.store/badge.svg" alt="Listed on Rustyard" height="24">
    </a>
  </p>

  <p>
    <a href="#features">Features</a> &middot;
    <a href="#installation">Installation</a> &middot;
    <a href="#getting-started">Getting started</a> &middot;
    <a href="#build-guide">Build guide</a>
  </p>
</div>

<p>
  <img src="docs/media/preview.png" alt="ClipX application preview" width="100%">
</p>

---

<a id="features"></a>
## One application. More possibilities.

| | |
| --- | --- |
| **Media Downloads**<br>Download videos, audio and playlists from supported platforms. | **Smart Download**<br>Reusable profiles with custom destinations for effortless downloads. |
| **Batch Download**<br>Multiple links, one operation. | **Media Converter**<br>Convert local media into different formats. |
| **Media Compressor**<br>Reduce file sizes with configurable quality. | **Download Manager**<br>Manage concurrent downloads and priorities. |
| **Storage**<br>Monitor disk space and deduplicated ClipX storage usage. | **Custom Destinations**<br>Set per-profile download folders and media-type organization rules. |
| **Personalization**<br>Built-in themes, custom colors and interface fonts. | **Desktop Integration**<br>Native notifications, system tray and automatic updates. |

---

## Installation

Official releases bundle `yt-dlp`, `FFmpeg`, `FFprobe`, and `Deno` so ClipX works out of the box.

| Platform | Architecture | Package | Download |
| --- | --- | --- | --- |
| Windows | `x86_64` | Installer (`.exe`) | [Latest release](https://github.com/vegecederi/ClipX/releases/latest) |
| Linux | `x86_64` | AppImage (`.AppImage`) | [Latest release](https://github.com/vegecederi/ClipX/releases/latest) |

### Windows

1. Download the `windows-x64-setup.exe` installer from the [latest release](https://github.com/vegecederi/ClipX/releases/latest).
2. Run the installer and follow the setup steps.
3. Open **ClipX** from the Start menu or desktop shortcut.

### Linux

1. Download the `linux-x86_64.AppImage` file from the [latest release](https://github.com/vegecederi/ClipX/releases/latest).
2. Make it executable and launch:

```bash
chmod +x ClipX-*-linux-x86_64.AppImage
./ClipX-*-linux-x86_64.AppImage
```

### Rustyard

If you use [Rustyard](https://rustyard.store/apps/clipx/), install ClipX directly with:

```bash
rustyard install clipx
```

---

## Getting started

### Smart Download

Copy a link, click **New download** (`Ctrl+N`), choose **Smart**, pick a profile, and click **Download**. Use **Manage profiles** to customize or create reusable presets.

### Custom Download

Choose **Custom** in **New download**, paste a link, select format, quality, subtitles, playlist items, and destination, then click **Download**.

### Batch Download

Choose **Batch** in **New download**, paste one URL per line, apply global or per-item options, and start every download together.

### Converter & Compressor

Open **Converter** or **Compressor** under **Tools**, drop local files (or click **Add files**), adjust output settings, and start processing.

---

## Technical information

<p>
  <img src="https://img.shields.io/badge/Rust-2024-1f2937?style=flat-square&logo=rust&logoColor=white" alt="Rust 2024" height="20">
  <img src="https://img.shields.io/badge/UI-GPUI-7864df?style=flat-square" alt="UI: GPUI" height="20">
  <a href="https://github.com/vegecederi/ClipX/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/vegecederi/ClipX/ci.yml?branch=main&style=flat-square&label=Build" alt="Build status" height="20"></a>
</p>

- **Technology stack:** Rust, GPUI & `gpui-component`, `yt-dlp`, `FFmpeg` & `FFprobe`, `Deno`, SQLite (`rusqlite`), Tokio, and Project Fluent (`en-US`, `pt-BR`).
- **Officially supported platforms:** Windows 10/11 (`x86_64` installer) and Linux (`x86_64` AppImage, built on Ubuntu 24.04 / `glibc 2.39+`). macOS and `ARM64` builds are not currently supported.

<a id="build-guide"></a>
<details>
<summary><strong>Build from source</strong></summary>

#### Prerequisites

- Stable [Rust toolchain](https://rustup.rs/) (edition 2024)
- Runtime tools (when running outside an official bundle): `yt-dlp`, `ffmpeg`, `ffprobe`, and optionally `deno`

#### Linux system dependencies (Ubuntu 24.04 / Debian)

```bash
sudo apt-get update
sudo apt-get install -y \
  pkg-config libfontconfig1-dev libfreetype6-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libx11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libssl-dev libvulkan-dev libasound2-dev libdbus-1-dev
```

#### Build, run, and test

```bash
git clone https://github.com/vegecederi/ClipX.git
cd ClipX

cargo build --workspace --locked
cargo run --locked
```

Optional Linux desktop entry and icon (`assets/icons/app/clipx.svg`):

```bash
./scripts/install-desktop.sh
```

Development checks:

```bash
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

</details>

<details>
<summary><strong>Security, integrity &amp; CLI flags</strong></summary>

- Official releases include SHA-256 checksums (`SHA256SUMS.txt`), CycloneDX SBOMs (`*.cdx.json`), and GitHub Actions Sigstore provenance attestations.
- The built-in Auto Updater verifies checksums and provenance before applying updates.
- See the [release security and verification guide](docs/security/release-security.md) for verification instructions.
- Headless CLI flags run without initializing the graphical interface:

```bash
clipx-app --version
clipx-app --help
```

</details>

<details>
<summary><strong>Keyboard shortcuts</strong></summary>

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

### Project & credits

- **Contributing:** Issues and pull requests are welcome on [GitHub](https://github.com/vegecederi/ClipX). Please run the checks inside **Build from source** before opening a pull request.
- **Third-party notices:** ClipX builds on `yt-dlp`, `yt-dlp-ejs`, `FFmpeg`, `FFprobe`, `GPUI`, `gpui-component`, `Tokio`, `SQLite`, `Project Fluent`, `rPGP`, `Lucide Icons`, `JetBrains Mono`, and `Adwaita Mono`. See [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
- **License:** Released under the [MIT License](LICENSE).

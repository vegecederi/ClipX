<div align="center">
  <p><picture><img src="assets/icons/app/icon.svg" alt="" width="128"></picture></p>
  <h1>ClipX</h1>
  <p>
    <a href="https://github.com/vegecederi/ClipX/releases/latest"><img src="https://img.shields.io/github/v/release/vegecederi/ClipX?style=flat-square&label=Version&labelColor=171c22&color=8065e8" alt="Latest version" height="20"></a>
    <picture><img src="https://img.shields.io/badge/Windows-x86__64-38b6e5?style=flat-square&labelColor=171c22" alt="Windows x86_64" height="20"></picture>
    <picture><img src="https://img.shields.io/badge/Linux-x86__64-30c6a0?style=flat-square&labelColor=171c22" alt="Linux x86_64" height="20"></picture>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-4b5563?style=flat-square&labelColor=171c22" alt="MIT License" height="20"></a>
    <a href="https://rustyard.store/apps/clipx/"><img src="https://img.shields.io/badge/Listed%20on-Rustyard-f7ad45?style=flat-square&labelColor=171c22" alt="Listed on Rustyard" height="20"></a>
  </p>
</div>

ClipX is a desktop app for downloading and editing video and audio, built with Rust and GPUI. It comes with Clippy, a built-in assistant, and a local REST API for your own scripts.

## Features

- **Downloader:** videos, audio and playlists from supported platforms, with reusable profiles, batch downloads and a managed queue.
- **Converter:** convert local media to other formats.
- **Compressor:** reduce file size with configurable quality.
- **Trimmer:** cut video and audio on a preview timeline, with accurate or lossless export.
- **Clippy:** ask in plain words and the assistant downloads, converts, compresses, trims and organizes for you.
- **REST API:** control ClipX from scripts and automations on your computer.

It also includes themes, interface fonts, storage monitoring, a system tray menu, notifications and automatic updates, in English, Brazilian Portuguese and Ukrainian.

## Clippy

Open Clippy with `Ctrl+Shift+A`, in a side panel or in its own window, and choose a provider in **Settings → Clippy**: OpenAI, Anthropic, Google Gemini, Ollama or any OpenAI-compatible server.

It can run downloads and media tools, search your library, manage download profiles and plan longer requests. Conversations are saved and searchable. You can turn its tools off or require confirmation for every change; destructive actions always ask first.

API keys are stored in the system credential store. Your messages, attached details and tool results are sent to the provider you choose, which may charge for them.

## REST API

The ClipX API manages downloads, the library, conversion, compression, trimming and live events while the app is running. It is off by default, listens only on `127.0.0.1` and requires a token. Enable it in **Settings → API**, then:

```bash
curl http://127.0.0.1:8765/api/v1/health
```

Interactive documentation is served at `http://127.0.0.1:8765/swagger-ui/`. See the [API guide](docs/api/README.md) for endpoints and examples.

## Installation

Download the package for your system from the [latest release](https://github.com/vegecederi/ClipX/releases/latest). Official packages include `yt-dlp`, `FFmpeg`, `FFprobe` and `Deno`.

### Windows

Run `ClipX-<version>-windows-x64-setup.exe` and open ClipX from the Start menu. Windows 10 and 11 are supported.

### Linux

The AppImage requires `glibc` 2.39 or newer. Make it executable and run it:

```bash
chmod +x ClipX-*-linux-x86_64.AppImage
./ClipX-*-linux-x86_64.AppImage
```

### Rustyard

```bash
rustyard install clipx
```

## Getting started

- **Smart download:** copy a link, open **New download** (`Ctrl+N`), choose **Smart**, pick a profile and click **Download**.
- **Custom download:** choose **Custom** to select format, quality, subtitles, playlist items and destination.
- **Batch download:** choose **Batch** and paste one link per line.
- **Media tools:** open **Converter**, **Compressor** or **Trimmer** under **Tools**, then add a file with **Open Media** or drop it into the window.

<details>
<summary>Keyboard shortcuts</summary>

| Shortcut | Action |
| --- | --- |
| `Ctrl+N` | New download |
| `Ctrl+Shift+A` | Open or close Clippy |
| `Ctrl+B` | Collapse or expand the sidebar |
| `Ctrl+F` | Search the current view |
| `Ctrl+,` | Settings |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / previous page |
| `Up` / `Down` | Previous / next item |
| `Enter` | Open the selected completed item |
| `Alt+Enter` | Item properties |
| `F2` | Rename |
| `Delete` | Delete, with confirmation |
| `Ctrl+C` | Copy the item URL |
| `Ctrl+A` | Select all visible items |
| `Esc` | Close the active dialog, search or window |

</details>

## Building from source

You need the stable [Rust toolchain](https://rustup.rs/). To use the app, `yt-dlp`, `ffmpeg` and `ffprobe` must be installed; `deno` is optional.

On Ubuntu 24.04 or Debian, install the system libraries first:

```bash
sudo apt-get update
sudo apt-get install -y \
  pkg-config libfontconfig1-dev libfreetype6-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libx11-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libssl-dev libvulkan-dev libasound2-dev libdbus-1-dev
```

Then build and run:

```bash
git clone https://github.com/vegecederi/ClipX.git
cd ClipX
cargo run --locked
```

On Linux, `./scripts/install-desktop.sh` adds a desktop entry and icon.

## Contributing

Issues and pull requests are welcome. Run the checks before opening a pull request:

```bash
python3 scripts/validate.py
```

## Security

Releases include SHA-256 checksums, CycloneDX SBOMs and GitHub provenance attestations. The built-in updater verifies checksums and provenance before installing. See [release security and verification](docs/security/release-security.md).

If ClipX fails to start, logs are in `%LOCALAPPDATA%\clipx\logs` on Windows and `~/.local/share/clipx/logs` on Linux.

## License

[MIT](LICENSE). Third-party components are listed in [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).

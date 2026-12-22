#!/usr/bin/env bash
# Package ClipX v26.1 Alpha with a directory of trusted standalone tools built for the current host.
set -euo pipefail
tools=${1:?Supply the directory containing yt-dlp, ffmpeg and ffprobe}
cd "$(dirname "$0")/.."
for tool in yt-dlp ffmpeg ffprobe; do
    test -x "$tools/$tool" || { echo "Missing executable $tool" >&2; exit 1; }
done
if head -c 2 "$tools/yt-dlp" | grep -q '^#!'; then
    echo "Use a standalone yt-dlp executable, not an interpreter script" >&2
    exit 1
fi
"$tools/yt-dlp" --version
"$tools/ffmpeg" -version
"$tools/ffprobe" -version
cargo build --release --locked
out=target/ClipX
mkdir -p "$out/bin"
install -m755 target/release/clipx-app "$out/clipx"
"$out/clipx" --version
install -m755 "$tools"/{yt-dlp,ffmpeg,ffprobe} "$out/bin/"
install -m644 assets/simple.svg "$out/"
install -m644 assets/clipx.svg "$out/"
install -m644 assets/clipx.desktop "$out/"

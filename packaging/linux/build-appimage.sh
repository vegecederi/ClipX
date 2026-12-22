#!/usr/bin/env bash
# Build ClipX-26.2-alpha-linux-x86_64.AppImage with bundled yt-dlp, ffmpeg, ffprobe, and deno.
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/../.." && pwd)"
tools_dir="${1:?Supply directory containing standalone yt-dlp, ffmpeg, ffprobe, and deno}"
out_name="${2:-ClipX-26.2-alpha-linux-x86_64.AppImage}"

cd "$repo_root"
for tool in yt-dlp ffmpeg ffprobe deno; do
    test -x "$tools_dir/$tool" || { echo "Missing executable: $tools_dir/$tool" >&2; exit 1; }
done

cargo build --release --locked

appdir="$repo_root/target/ClipX.AppDir"
rm -rf "$appdir"
mkdir -p \
    "$appdir/usr/bin/bin" \
    "$appdir/usr/share/applications" \
    "$appdir/usr/share/icons/hicolor/scalable/apps" \
    "$repo_root/dist"

install -m755 "$repo_root/target/release/clipx-app" "$appdir/usr/bin/clipx-app"
install -m755 "$tools_dir/yt-dlp" "$appdir/usr/bin/bin/yt-dlp"
install -m755 "$tools_dir/ffmpeg" "$appdir/usr/bin/bin/ffmpeg"
install -m755 "$tools_dir/ffprobe" "$appdir/usr/bin/bin/ffprobe"
install -m755 "$tools_dir/deno" "$appdir/usr/bin/bin/deno"

install -m644 "$repo_root/assets/clipx.desktop" "$appdir/usr/share/applications/clipx.desktop"
install -m644 "$repo_root/assets/clipx.desktop" "$appdir/clipx.desktop"
install -m644 "$repo_root/assets/clipx.svg" "$appdir/usr/share/icons/hicolor/scalable/apps/clipx.svg"
install -m644 "$repo_root/assets/clipx.svg" "$appdir/clipx.svg"
ln -sf clipx.svg "$appdir/.DirIcon"

install -m644 "$repo_root/LICENSE" "$appdir/usr/share/LICENSE"
install -m644 "$repo_root/THIRD_PARTY_LICENSES.txt" "$appdir/usr/share/THIRD_PARTY_LICENSES.txt"

cat > "$appdir/AppRun" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin/bin:$PATH"
exec "$HERE/usr/bin/clipx-app" "$@"
EOF
chmod +x "$appdir/AppRun"

tool_bin="${APPIMAGETOOL:-appimagetool}"
if ! command -v "$tool_bin" >/dev/null 2>&1 && [ ! -x "$tool_bin" ]; then
    tool_bin="$repo_root/target/appimagetool-x86_64.AppImage"
    if [ ! -x "$tool_bin" ]; then
        curl -fsSL -o "$tool_bin" \
            "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage"
        chmod +x "$tool_bin"
    fi
fi

ARCH=x86_64 "$tool_bin" --appimage-extract-and-run "$appdir" "$repo_root/dist/$out_name"
chmod +x "$repo_root/dist/$out_name"
echo "Built $repo_root/dist/$out_name"

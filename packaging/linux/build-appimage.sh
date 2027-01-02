#!/usr/bin/env bash
# Build ClipX-27.1-linux-x86_64.AppImage with bundled yt-dlp, ffmpeg, ffprobe, and deno.
set -euo pipefail

repo_root="$(cd "$(dirname "$0")/../.." && pwd)"
tools_dir="${1:?Supply directory containing standalone yt-dlp, ffmpeg, ffprobe, and deno}"
out_name="${2:-ClipX-27.1-linux-x86_64.AppImage}"

cd "$repo_root"
for tool in yt-dlp ffmpeg ffprobe deno; do
    test -x "$tools_dir/$tool" || { echo "Missing executable: $tools_dir/$tool" >&2; exit 1; }
done
(cd "$tools_dir" && sha256sum --check --strict "$repo_root/packaging/linux/tools.sha256")

mkdir -p "$repo_root/target"
# Revalidate cached files and any explicitly supplied AppImageTool before use.
tool_bin="${APPIMAGETOOL:-$repo_root/target/appimagetool-x86_64.AppImage}"
runtime="$repo_root/target/runtime-x86_64"
if [ -n "${APPIMAGETOOL:-}" ]; then
    tool_bin="$(command -v "$tool_bin")"
fi

if [ -z "${APPIMAGETOOL:-}" ] && [ ! -f "$tool_bin" ]; then
    curl -fsSL -o "$tool_bin" \
        "https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage"
fi
if [ ! -f "$runtime" ]; then
    curl -fsSL -o "$runtime" \
        "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64"
fi

printf '%s  %s\n' 'ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0' "$tool_bin" | sha256sum --check --strict
printf '%s  %s\n' '2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d' "$runtime" | sha256sum --check --strict
chmod +x "$tool_bin"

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
(cd "$appdir/usr/bin/bin" && sha256sum --check --strict "$repo_root/packaging/linux/tools.sha256")

install -m644 "$repo_root/assets/clipx.desktop" "$appdir/usr/share/applications/clipx.desktop"
install -m644 "$repo_root/assets/clipx.desktop" "$appdir/clipx.desktop"
install -m644 "$repo_root/assets/icons/app/icon.svg" "$appdir/usr/share/icons/hicolor/scalable/apps/clipx.svg"
install -m644 "$repo_root/assets/icons/app/icon.svg" "$appdir/clipx.svg"
for size in 16 24 32 48 64 128 256 512; do
    install -Dm644 "$repo_root/assets/icons/app/png/$size.png" \
        "$appdir/usr/share/icons/hicolor/${size}x${size}/apps/clipx.png"
done
install -m644 "$repo_root/assets/icons/app/png/256.png" "$appdir/.DirIcon"

install -m644 "$repo_root/LICENSE" "$appdir/usr/share/LICENSE"
install -m644 "$repo_root/THIRD_PARTY_LICENSES.txt" "$appdir/usr/share/THIRD_PARTY_LICENSES.txt"

cat > "$appdir/AppRun" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail
HERE="$(dirname "$(readlink -f "$0")")"
export PATH="$HERE/usr/bin/bin${PATH:+:$PATH}"
exec "$HERE/usr/bin/clipx-app" "$@"
EOF
chmod +x "$appdir/AppRun"

ARCH=x86_64 "$tool_bin" --appimage-extract-and-run --runtime-file "$runtime" "$appdir" "$repo_root/dist/$out_name"
chmod +x "$repo_root/dist/$out_name"
echo "Built $repo_root/dist/$out_name"

#!/usr/bin/env bash
# Install ClipX desktop entry and official application icon (assets/icons/app/clipx.svg) for the current user.
set -euo pipefail
repo_root="$(cd "$(dirname "$0")/.." && pwd)"
bin_path="${1:-$repo_root/target/debug/clipx-app}"

icon_dir="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"
app_dir="${XDG_DATA_HOME:-$HOME/.local/share}/applications"

mkdir -p "$icon_dir" "$app_dir"
install -m644 "$repo_root/assets/icons/app/clipx.svg" "$icon_dir/clipx.svg"
sed "s|^Exec=.*|Exec=$bin_path|" "$repo_root/assets/clipx.desktop" > "$app_dir/clipx.desktop"
chmod 644 "$app_dir/clipx.desktop"

if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor" >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$app_dir" >/dev/null 2>&1 || true
fi

echo "Installed ClipX icon to $icon_dir/clipx.svg and desktop entry to $app_dir/clipx.desktop"

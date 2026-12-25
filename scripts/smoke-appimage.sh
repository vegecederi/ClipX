#!/usr/bin/env bash
# Validate a built Linux x86_64 AppImage in a clean headless environment
# mirroring Rustyard's Ubuntu 24.04 compatibility checks.
set -euo pipefail
export LC_ALL=C

usage() {
    echo "Usage: $0 <path-to-appimage> [--expected-glibc MAX_VER] [--expected-version STR] [--allow-no-fuse]" >&2
    exit 2
}

[ $# -ge 1 ] || usage
appimage="$(realpath "$1")"
shift

max_glibc="2.39"
expected_version=""
allow_no_fuse=0

while [ $# -gt 0 ]; do
    case "$1" in
        --expected-glibc)
            [ $# -ge 2 ] || usage
            max_glibc="$2"
            shift 2
            ;;
        --expected-version)
            [ $# -ge 2 ] || usage
            expected_version="$2"
            shift 2
            ;;
        --allow-no-fuse)
            allow_no_fuse=1
            shift
            ;;
        *)
            echo "Unknown option: $1" >&2
            usage
            ;;
    esac
done

fail() {
    echo "FAIL: $*" >&2
    exit 1
}

check_no_loader_errors() {
    local label="$1"
    local stderr_file="$2"
    if grep -qE "error while loading shared libraries|version \`GLIBC_|dyld: Library not loaded|dyld\[|cannot execute binary file" "$stderr_file"; then
        echo "--- stderr ($label) ---" >&2
        cat "$stderr_file" >&2
        fail "$label reported a dynamic loader error"
    fi
}

check_max_symbol_versions() {
    local bin="$1"
    local max_g="$2"
    python3 - "$bin" "$max_g" << 'PY'
import re
import subprocess
import sys

binary, max_glibc = sys.argv[1], sys.argv[2]

def ver_tuple(v):
    return tuple(int(p) for p in v.split("."))

max_g_tuple = ver_tuple(max_glibc)
out = subprocess.check_output(["readelf", "-V", binary], text=True, errors="replace")

found = {}
for prefix in ("GLIBC_", "GLIBCXX_", "CXXABI_"):
    vers = sorted({m.group(0)[len(prefix):] for m in re.finditer(rf"{prefix}\d+(?:\.\d+)*", out)}, key=ver_tuple)
    if vers:
        found[prefix.rstrip("_")] = vers[-1]

print(f"Symbol ceilings for {binary}: {found}")
if "GLIBC" in found and ver_tuple(found["GLIBC"]) > max_g_tuple:
    print(f"FAIL: {binary} requires GLIBC_{found['GLIBC']} which exceeds max allowed GLIBC_{max_glibc}", file=sys.stderr)
    sys.exit(1)
PY
}

check_elf_x86_64() {
    local bin="$1"
    local hdr
    hdr="$(readelf -h "$bin")" || fail "readelf failed on $bin"
    echo "$hdr" | grep -q "Class:[[:space:]]*ELF64" || fail "$bin is not ELF64"
    echo "$hdr" | grep -q "Machine:[[:space:]]*Advanced Micro Devices X86-64" || fail "$bin is not x86-64"
}

check_ldd_complete() {
    local bin="$1"
    local out
    out="$(ldd "$bin" 2>&1)" || fail "ldd failed on $bin: $out"
    echo "--- ldd ($bin) ---"
    echo "$out"
    if echo "$out" | grep -q "not found"; then
        fail "$bin has missing shared libraries"
    fi
}

echo "==> Checking AppImage integrity, architecture, and permissions: $appimage"
[ -f "$appimage" ] || fail "AppImage does not exist: $appimage"
[ -s "$appimage" ] || fail "AppImage is empty: $appimage"
[ -x "$appimage" ] || fail "AppImage is not executable: $appimage"

check_elf_x86_64 "$appimage"

magic="$(dd if="$appimage" bs=1 skip=8 count=3 status=none | od -An -tx1 | tr -d ' \n')"
[ "$magic" = "414902" ] || fail "AppImage Type 2 magic missing (expected 414902 'AI\\x02', got '$magic')"
echo "AppImage size: $(stat -c '%s' "$appimage") bytes, mode: $(stat -c '%a' "$appimage"), magic: AI\\x02 OK"

work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT

echo "==> Extracting AppImage headlessly"
(
    cd "$work"
    timeout 60 "$appimage" --appimage-extract >"$work/extract.log" 2>"$work/extract.err"
) || {
    cat "$work/extract.err" >&2
    fail "AppImage extraction failed or timed out"
}

root="$work/squashfs-root"
[ -d "$root" ] || fail "Extraction did not produce squashfs-root"
[ -x "$root/AppRun" ] || fail "Extracted AppRun missing or not executable"
[ -x "$root/usr/bin/clipx-app" ] || fail "Extracted usr/bin/clipx-app missing or not executable"
[ -f "$root/clipx.desktop" ] || fail "Extracted clipx.desktop missing"
[ -f "$root/clipx.svg" ] || fail "Extracted clipx.svg missing"
[ -f "$root/usr/share/LICENSE" ] || fail "Extracted LICENSE missing"
[ -f "$root/usr/share/THIRD_PARTY_LICENSES.txt" ] || fail "Extracted THIRD_PARTY_LICENSES.txt missing"

for tool in yt-dlp ffmpeg ffprobe deno; do
    [ -x "$root/usr/bin/bin/$tool" ] || fail "Bundled tool missing or not executable: $tool"
done

echo "==> Auditing ELF metadata, dynamic libraries, and symbol versions"
check_elf_x86_64 "$root/usr/bin/clipx-app"
readelf -d "$root/usr/bin/clipx-app" | grep -E 'NEEDED|RUNPATH|RPATH' || true
check_ldd_complete "$root/usr/bin/clipx-app"
check_max_symbol_versions "$root/usr/bin/clipx-app" "$max_glibc"

for tool in yt-dlp ffmpeg ffprobe deno; do
    check_elf_x86_64 "$root/usr/bin/bin/$tool"
    check_max_symbol_versions "$root/usr/bin/bin/$tool" "$max_glibc"
done

run_headless() {
    local label="$1"
    local exe="$2"
    local arg="$3"
    local expect_help="$4"
    local home="$work/home-$(echo "$label" | tr -cs 'a-zA-Z0-9' '-')"
    local out_file="$home.stdout"
    local err_file="$home.stderr"
    mkdir -p "$home" "$home/.config" "$home/.local/share" "$home/.cache" "$home/runtime"
    chmod 700 "$home/runtime"

    echo "==> Headless test: $label ($arg)"
    if ! env -i \
        PATH="/usr/local/bin:/usr/bin:/bin" \
        HOME="$home" \
        XDG_CONFIG_HOME="$home/.config" \
        XDG_DATA_HOME="$home/.local/share" \
        XDG_CACHE_HOME="$home/.cache" \
        XDG_RUNTIME_DIR="$home/runtime" \
        timeout 15 "$exe" "$arg" </dev/null >"$out_file" 2>"$err_file"; then
        echo "--- stdout ($label) ---" >&2
        cat "$out_file" >&2 || true
        echo "--- stderr ($label) ---" >&2
        cat "$err_file" >&2 || true
        fail "$label ($arg) exited non-zero or timed out"
    fi

    check_no_loader_errors "$label ($arg)" "$err_file"

    local out_text
    out_text="$(cat "$out_file")"
    [ -n "$out_text" ] || fail "$label ($arg) produced empty stdout"
    echo "    stdout: $(head -n 1 "$out_file")"

    if [ -n "$expected_version" ] && ! grep -qF "$expected_version" "$out_file"; then
        fail "$label ($arg) output did not contain expected version '$expected_version'"
    fi
    if [ "$expect_help" = "1" ]; then
        grep -q -- "--help" "$out_file" || fail "$label ($arg) missing --help in output"
        grep -q -- "--version" "$out_file" || fail "$label ($arg) missing --version in output"
    fi

    # Ensure CLI flags did not initialize DB, IPC, config, or cache state.
    if find "$home/.config" "$home/.local/share" "$home/.cache" "$home/runtime" -mindepth 1 -print -quit | grep -q .; then
        echo "--- created files ($label) ---" >&2
        find "$home/.config" "$home/.local/share" "$home/.cache" "$home/runtime" -mindepth 1 >&2
        fail "$label ($arg) initialized unexpected files in XDG directories"
    fi
}

run_headless "extracted-AppRun-version" "$root/AppRun" "--version" 0
run_headless "extracted-AppRun-V" "$root/AppRun" "-V" 0
run_headless "extracted-AppRun-help" "$root/AppRun" "--help" 1
run_headless "extracted-AppRun-h" "$root/AppRun" "-h" 1

echo "==> Testing packed AppImage via --appimage-extract-and-run"
for flag in --version --help; do
    eh=0
    [ "$flag" = "--help" ] && eh=1
    home="$work/home-packed-${flag#--}"
    mkdir -p "$home" "$home/.config" "$home/.local/share" "$home/.cache" "$home/runtime"
    chmod 700 "$home/runtime"
    env -i \
        PATH="/usr/local/bin:/usr/bin:/bin" \
        HOME="$home" \
        XDG_CONFIG_HOME="$home/.config" \
        XDG_DATA_HOME="$home/.local/share" \
        XDG_CACHE_HOME="$home/.cache" \
        XDG_RUNTIME_DIR="$home/runtime" \
        APPIMAGE_EXTRACT_AND_RUN=1 \
        timeout 30 "$appimage" "$flag" </dev/null >"$home.stdout" 2>"$home.stderr" \
        || { cat "$home.stderr" >&2; fail "Packed AppImage ($flag) via APPIMAGE_EXTRACT_AND_RUN failed"; }
    check_no_loader_errors "packed-AppImage ($flag)" "$home.stderr"
    [ -s "$home.stdout" ] || fail "Packed AppImage ($flag) produced empty stdout"
    if [ -n "$expected_version" ] && ! grep -qF "$expected_version" "$home.stdout"; then
        fail "Packed AppImage ($flag) missing expected version '$expected_version'"
    fi
    if [ "$eh" = "1" ]; then
        grep -q -- "--help" "$home.stdout" || fail "Packed AppImage ($flag) missing --help"
        grep -q -- "--version" "$home.stdout" || fail "Packed AppImage ($flag) missing --version"
    fi
    echo "    packed $flag OK: $(head -n 1 "$home.stdout")"
done

if [ -e /dev/fuse ] && [ -r /dev/fuse ] && [ -w /dev/fuse ]; then
    echo "==> Testing direct FUSE AppImage execution (matching Rustyard)"
    for flag in --version --help; do
        home="$work/home-fuse-${flag#--}"
        mkdir -p "$home" "$home/.config" "$home/.local/share" "$home/.cache" "$home/runtime"
        chmod 700 "$home/runtime"
        if env -i \
            PATH="/usr/local/bin:/usr/bin:/bin" \
            HOME="$home" \
            XDG_CONFIG_HOME="$home/.config" \
            XDG_DATA_HOME="$home/.local/share" \
            XDG_CACHE_HOME="$home/.cache" \
            XDG_RUNTIME_DIR="$home/runtime" \
            timeout 20 "$appimage" "$flag" </dev/null >"$home.stdout" 2>"$home.stderr"; then
            check_no_loader_errors "fuse-AppImage ($flag)" "$home.stderr"
            [ -s "$home.stdout" ] || fail "FUSE AppImage ($flag) produced empty stdout"
            echo "    fuse $flag OK: $(head -n 1 "$home.stdout")"
        elif [ "$allow_no_fuse" = "1" ]; then
            echo "    WARNING: FUSE execution unavailable on this host (--allow-no-fuse set)"
            cat "$home.stderr" >&2 || true
            break
        else
            cat "$home.stderr" >&2 || true
            fail "Direct FUSE AppImage execution ($flag) failed"
        fi
    done
else
    echo "==> /dev/fuse not accessible on this host; skipping direct FUSE mount check"
fi

echo "==> PASS: AppImage compatibility smoke test succeeded (max GLIBC <= $max_glibc)"

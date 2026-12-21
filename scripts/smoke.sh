#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
dir=$(mktemp -d)
trap 'if [[ -n ${server:-} ]]; then kill "$server" 2>/dev/null || true; fi; rm -rf -- "$dir"' EXIT
ffmpeg -hide_banner -loglevel error -f lavfi -i testsrc2=size=640x360:rate=24 -f lavfi -i sine -t 16 -c:v mpeg4 -q:v 3 -c:a aac -shortest "$dir/sample.mp4"
ffmpeg -v error -i "$dir/sample.mp4" -map 0:v -map 0:a -c copy -f dash -seg_duration 3 "$dir/stream.mpd"
python3 scripts/fixture.py "$dir/sample.mp4" >"$dir/server.log" 2>&1 &
server=$!
sleep 1
kill -0 "$server"
cargo test --workspace --locked local_media -- --ignored
grep "^Resume offset" "$dir/server.log"

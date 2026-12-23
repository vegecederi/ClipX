#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/security-tools
archive=target/security-tools/cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz
curl -fsSL -o "$archive" "https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-x86_64-unknown-linux-musl.tar.gz"
printf '%s  %s\n' 'f035cdae94653ba549241b4ef9e442b35649e9f7f5c1ee462381571763a9ff8c' "$archive" | sha256sum --check --strict
tar -xzf "$archive" -C target/security-tools
target/security-tools/cargo-deny-0.22.3-x86_64-unknown-linux-musl/cargo-deny --locked check advisories bans sources

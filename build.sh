#!/usr/bin/env bash
# Builds Wallpapers for 64-bit Windows inside a throwaway container (nothing is installed on the host).
#   ./build.sh          tests (Linux) + release exe + installer -> dist/wallpapers.exe, dist/Wallpapers-Setup-<version>.exe
#   ./build.sh test     only the unit tests
# Build cache and target dir live outside the synced project: ~/.cache/wallpapers-build/
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
IMG=localhost/wallpapers-build:1
CACHE="$HOME/.cache/wallpapers-build"
mkdir -p "$CACHE/registry" "$CACHE/git" "$CACHE/target" dist
podman image exists "$IMG" || podman build -t "$IMG" -f tools/Containerfile.build tools/
run() {
  podman run --rm --userns keep-id -v "$PWD:/src:Z" -v "$CACHE/registry:/cargo/registry:Z" -v "$CACHE/git:/cargo/git:Z" \
    -v "$CACHE/target:/target:Z" -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -w /src "$IMG" bash -c "$1"
}
run "cargo test --release 2>&1"
[ "${1:-}" = test ] && exit 0
run "cargo build --release --target x86_64-pc-windows-gnu 2>&1"
cp "$CACHE/target/x86_64-pc-windows-gnu/release/wallpapers.exe" dist/wallpapers.exe
ls -la dist/wallpapers.exe
file dist/wallpapers.exe 2>/dev/null || true
VERSION=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
run "cd installer && makensis -V2 -DVERSION=$VERSION wallpapers.nsi 2>&1"
ls -la "dist/Wallpapers-Setup-$VERSION.exe"

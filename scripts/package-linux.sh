#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
variant="${1:-terminal}"
case "$variant" in
    terminal) features=() ;;
    desktop) features=(--features desktop) ;;
    *) printf 'Usage: bash scripts/package-linux.sh [terminal|desktop]\n' >&2; exit 2 ;;
esac
if [[ "${2:-}" != --built ]]; then
    cargo build --locked --release --no-default-features "${features[@]}"
fi
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/bin" "$stage/deploy/linux"
install -m 755 target/release/RustSystemMQTTor "$stage/bin/rustsystemmqttor"
cp -R deploy/linux/system deploy/linux/user "$stage/deploy/linux/"
cp README.md config.example.toml "$stage/"
cp deploy/linux/README.md "$stage/deploy/linux/"
if [[ "$variant" == desktop ]]; then
    cp deploy/linux/rustsystemmqttor.desktop "$stage/deploy/linux/"
    icon="$(find target/release/build -path '*/out/RustSystemMQTTor.png' -print -quit)"
    test -n "$icon"
    cp "$icon" "$stage/deploy/linux/rustsystemmqttor.png"
fi
archive="target/RustSystemMQTTor-linux-$(uname -m)-$variant.tar.gz"
tar -czf "$archive" -C "$stage" .
printf '%s\n' "$archive"
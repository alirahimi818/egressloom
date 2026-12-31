#!/bin/sh
# Local, unsigned native preview; no installation or publication.
set -eu
cd "$(dirname "$0")/../.."
cargo build --release --locked --bin egressloom-offline
host=$(rustc -vV | sed -n 's/^host: //p')
out="${CARGO_TARGET_DIR:-target}"
archive="$out/egressloom-offline-$host.tar.gz"
temp=$(mktemp "$archive.XXXXXXXX")
trap 'rm -f "$temp"' EXIT
trap 'exit 1' HUP INT TERM
COPYFILE_DISABLE=1 tar -czf "$temp" -C "$out/release" egressloom-offline \
    -C "$PWD" LICENSE -C "$PWD/docs" offline.md -C "$PWD/examples/offline" request.json approval.json deny.json
mv -f "$temp" "$archive"

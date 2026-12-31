#!/bin/sh
# Local, unsigned native preview; no installation or publication.
set -eu
cd "$(dirname "$0")/../.."
cargo build --release --locked --bin egressloom-offline
host=$(rustc -vV | sed -n 's/^host: //p')
out="${CARGO_TARGET_DIR:-target}"
tar -czf "$out/egressloom-offline-$host.tar.gz" -C "$out/release" egressloom-offline \
    -C "$PWD" LICENSE -C "$PWD/docs" offline.md -C "$PWD/examples/offline" request.json approval.json deny.json

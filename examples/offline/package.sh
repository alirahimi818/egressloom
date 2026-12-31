#!/bin/sh
# Local, unsigned native preview; no installation or publication.
set -eu
cd "$(dirname "$0")/../.."
cargo build --release --locked --bin egressloom-offline
host=$(rustc -vV | sed -n 's/^host: //p')
out="${CARGO_TARGET_DIR:-target}"
archive="$out/egressloom-offline-$host.tar.gz"
stage=$(mktemp -d "$out/egressloom-package.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
trap 'exit 1' HUP INT TERM
# A private build (umask 077) can produce a 0700 executable. Normalize
# only the packaged copy; the consumer need not own the original build.
install -m 0755 "$out/release/egressloom-offline" "$stage/egressloom-offline"
COPYFILE_DISABLE=1 tar -czf "$stage/bundle.tar.gz" -C "$stage" egressloom-offline \
    -C "$PWD" LICENSE -C "$PWD/docs" offline.md -C "$PWD/examples/offline" install.sh request.json approval.json deny.json record.json record-schema.json
mv -f "$stage/bundle.tar.gz" "$archive"

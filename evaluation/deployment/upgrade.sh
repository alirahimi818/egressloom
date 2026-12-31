#!/bin/sh
# Rehearse interrupted upgrades using only the locally built preview.
set -eu
umask 077
cd "$(dirname "$0")/../.."
sh examples/offline/package.sh
host=$(rustc -vV | sed -n 's/^host: //p')
archive="${CARGO_TARGET_DIR:-target}/egressloom-offline-$host.tar.gz"
exec sh evaluation/deployment/check-archive.sh "$archive" "$@"

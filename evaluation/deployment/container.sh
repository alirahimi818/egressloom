#!/bin/sh
# Probe the exact archive from test-install, not an independently rebuilt binary.
set -eu
cd "$(dirname "$0")/../.."
host=$(rustc -vV | sed -n 's/^host: //p')
out=${CARGO_TARGET_DIR:-target}
unpacked=$(mktemp -d "$out/unpacked.XXXXXXXX")
trap 'rm -rf "$unpacked"' EXIT
tar -xzf "$out/egressloom-offline-$host.tar.gz" -C "$unpacked"
binary=$(cd "$unpacked" && pwd -P)/egressloom-offline
stat -c 'Packaged executable: %a %u:%g' "$binary"
test "$(stat -c %a "$binary")" = 755
docker run --rm --network none --read-only --tmpfs /tmp:mode=1777 \
    --user 65534:65534 --cap-drop ALL --security-opt no-new-privileges \
    -v "$binary:/offline:ro" -v "$PWD/evaluation/deployment/probe.sh:/probe.sh:ro" \
    ubuntu:24.04 sh /probe.sh /offline

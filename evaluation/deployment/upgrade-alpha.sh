#!/bin/sh
# Build the pinned alpha from repository history, not an arbitrary downloaded executable.
set -eu
umask 077
cd "$(dirname "$0")/../.."
revision=19ff380da4341c442d2be3a3f4b0cccc99d1289d
test "$(git rev-parse 'v0.1.0-alpha.1^{commit}')" = "$revision"
work=$(mktemp -d "${TMPDIR:-/tmp}/egressloom-alpha.XXXXXXXX")
work=$(cd "$work" && pwd -P)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
git archive --format=tar --output="$work/source.tar" "$revision" Cargo.toml Cargo.lock src packs
tar -xf "$work/source.tar" -C "$work"
cargo build --offline --locked --release --manifest-path "$work/Cargo.toml" \
    --target-dir "$work/build" --bin egressloom-offline
old="$work/build/release/egressloom-offline"
test "$("$old" --version)" = "egressloom-offline 0.1.0-alpha.1"
sh evaluation/deployment/upgrade.sh "$old"

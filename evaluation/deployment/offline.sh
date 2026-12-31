#!/bin/sh
# Exercise Cargo packaging only in a disposable prefix, never the user's bin.
set -eu
umask 077
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/egressloom.XXXXXXXX")
work=$(cd "$work" && pwd -P)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
prefix="$work/user install"
mkdir -p "$prefix/bin"
printf 'unrelated\n' > "$prefix/bin/keep"
binary="$prefix/bin/egressloom-offline"

install_cli() {
    cargo install --locked --path . --root "$prefix" --bin egressloom-offline
    test -x "$binary"
}

remove_cli() {
    cargo uninstall --root "$prefix" egressloom
    test ! -e "$binary"
    test "$(cat "$prefix/bin/keep")" = unrelated
}

install_cli
sh evaluation/deployment/probe.sh "$binary"
remove_cli

install_cli
sh evaluation/deployment/probe.sh "$binary"
remove_cli
echo "Offline install, isolated checks, failed setup cleanup and reinstall passed."

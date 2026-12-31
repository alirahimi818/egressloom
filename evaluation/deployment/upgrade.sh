#!/bin/sh
# Rehearse interrupted upgrades using only the locally built preview.
set -eu
umask 077
cd "$(dirname "$0")/../.."
work=$(mktemp -d "${TMPDIR:-/tmp}/egressloom-upgrade.XXXXXXXX")
work=$(cd "$work" && pwd -P)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
sh examples/offline/package.sh
host=$(rustc -vV | sed -n 's/^host: //p')
archive="${CARGO_TARGET_DIR:-target}/egressloom-offline-$host.tar.gz"
bundle="$work/unpacked"
prefix="$work/local install"
mkdir "$bundle" "$prefix"
: > "$prefix/.egressloom-upgrade-fixture"
tar -xzf "$archive" -C "$bundle"
for file in LICENSE offline.md request.json approval.json deny.json record.json record-schema.json egressloom-offline; do
    test -s "$bundle/$file"
done
cmp LICENSE "$bundle/LICENSE"
cmp docs/offline.md "$bundle/offline.md"
for file in request.json approval.json deny.json record.json record-schema.json; do
    cmp "examples/offline/$file" "$bundle/$file"
done
binary="$bundle/egressloom-offline"
active="$prefix/egressloom-offline"
previous=${1:-$binary}
if test "$#" -gt 0; then
    test -x "$previous"
    if cmp -s "$previous" "$binary"; then
        echo "Expected distinct builds" >&2
        exit 1
    fi
fi
cp "$previous" "$active"
ln "$active" "$work/original"
printf 'preserve\n' > "$prefix/settings"

check_policy() {
    status=0
    "$active" inspect --policy "$bundle/$1.json" < "$bundle/request.json" > "$work/output" || status=$?
    test "$status" = "$2"
    test ! -s "$work/output"
}

step() {
    sh evaluation/deployment/transaction.sh "$prefix" "$@"
}

assert_original() {
    test "$active" -ef "$work/original"
    cmp "$active" "$previous"
    test ! -e "$prefix/pending"
    test ! -e "$prefix/candidate"
    test "$(cat "$prefix/settings")" = preserve
    sh evaluation/deployment/probe.sh "$active"
}

assert_original
check_policy approval 4
check_policy deny 3

# Bad input never reaches activation.
printf 'not executable' > "$work/broken"
if step prepare "$work/broken"; then exit 1; fi
assert_original

# Stop at each boundary. Recovery starts in a fresh process, without memory
# of the previous phase, and remains safe on a second invocation.
for boundary in prepared activated; do
    step prepare "$binary"
    if test "$boundary" = activated; then
        step activate
        test ! "$active" -ef "$work/original"
    fi
    step recover
    step recover
    assert_original
done

# Model a damaged installation after the atomic switch.
step prepare "$binary"
step activate
chmod -x "$active"
if step verify; then exit 1; fi
assert_original

# A successful commit must survive recovery without reverting to the old inode.
step prepare "$binary"
step activate
ln "$active" "$work/replacement"
step verify
step recover
test "$active" -ef "$work/replacement"
cmp "$active" "$binary"
test ! "$active" -ef "$work/original"
test ! -e "$prefix/pending"
test "$(cat "$prefix/settings")" = preserve
check_policy approval 4
check_policy deny 3
echo "Archive, rejected candidate, two interruption boundaries, rollback and commit passed."

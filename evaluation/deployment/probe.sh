#!/bin/sh
# Run a standalone binary outside the source tree, with no tools on PATH.
set -eu
binary=$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")
if ! test -x "$binary"; then
    echo "Offline binary missing or not executable by uid $(id -u)" >&2
    ls -ln "$binary" >&2 || :
    exit 1
fi
umask 077
work=$(mktemp -d "${TMPDIR:-/tmp}/egressloom-probe.XXXXXXXX")
work=$(cd "$work" && pwd -P)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
home="$work/empty home"
mkdir "$home"

isolated() (
    cd "$home"
    env -i HOME="$home" PATH="$home" "$binary" "$@"
)

isolated self-test
printf '%s' '{"input":"qa@example.invalid / B-AB 1234"}' | isolated inspect > "$work/result"
grep -Eq '^\{"input":"\[EL_[^]]+\] / \[EL_[^]]+\]"\}$' "$work/result"
if grep -Eq 'qa@|B-AB 1234' "$work/result"; then exit 1; fi
printf '{}' > "$work/broken-policy"
status=0
isolated inspect --policy "$work/broken-policy" </dev/null > "$work/result" || status=$?
test "$status" = 2
test ! -s "$work/result"
test -z "$(ls -A "$home")"

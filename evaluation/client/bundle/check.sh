#!/bin/sh
# Install a portable copy only in a freshly allocated synthetic home.
set -eu
umask 077
case "$1" in /*) archive=$1 ;; *) archive=$PWD/$1 ;; esac
home=$(mktemp -d)
export HOME="$home"
mkdir "$home/check suite" "$home/tmp"
export TMPDIR="$home/tmp"
cd "$home"
installed="$home/check suite/egressloom-check.pyz"
cp "$archive" "$installed"
check() { python3 -I -S "$installed" "$@"; }
for client in claude codex opencode; do
    check "$client"
done
# A disabled route must fail, not silently use the built-in demo defaults.
cat > routes.json <<'JSON'
{"schema":1,"routes":{"claude":{"enabled":false,"provider":"anthropic","model":"claude-test","timeout_seconds":30}}}
JSON
if check claude --settings routes.json > result; then exit 1; fi
grep -q '"requests": 0' result
grep -q '"failed_phase": "initial"' result
cmp "$archive" "$installed"
rm "$installed" routes.json result
rmdir "$home/check suite" "$home/tmp"
cd /
rmdir "$home"
echo 'Standalone route checks, disabled route and portable removal passed.'

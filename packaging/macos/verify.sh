#!/bin/sh
set -eu
mount=$(mktemp -d)
hdiutil attach -quiet -readonly -nobrowse -mountpoint "$mount" "$1"
trap 'hdiutil detach -quiet "$mount"; rmdir "$mount"' EXIT
test "$(readlink "$mount/Applications")" = /Applications
app=$mount/EgressLoom.app
codesign --verify --deep --strict "$app"
test -s "$app/Contents/Resources/EgressLoom.icns"
test -s "$app/Contents/Resources/panel/index.html"
test -s "$app/Contents/Resources/panel/results.js"
"$app/Contents/MacOS/egressloom-cli" self-test

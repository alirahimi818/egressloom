#!/bin/sh
# Cross-build the x64 offline CLI and its per-user Windows Installer package.
set -eu
out=${CARGO_TARGET_DIR:-target}
triple=x86_64-pc-windows-gnu
cargo build --locked --release --target "$triple" --bin egressloom
version=$(cargo pkgid --locked egressloom)
version=${version##*@}
printf '%s\n' "$version" | grep -Eq '^[0-9]+[.][0-9]+[.][0-9]+(-(alpha|beta|rc)[.][0-9]{1,2})?$'
# MSI compares only three numeric fields. Reserve 400 slots per patch.
base=${version%%-*}
patch=${base##*.}
case "$version" in
    *-alpha.*) offset=${version##*.} ;;
    *-beta.*) offset=$((100 + ${version##*.})) ;;
    *-rc.*) offset=$((200 + ${version##*.})) ;;
    *) offset=300 ;;
esac
build=$((patch * 400 + offset))
test "$build" -le 65535
stage=$(mktemp -d "$out/msi.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
trap 'exit 1' HUP INT TERM
cp "$out/$triple/release/egressloom.exe" LICENSE docs/offline.md packaging/windows/egressloom.wxs "$stage/"
file=egressloom-$version-x64.msi
(
    cd "$stage"
    wixl -a x64 -D "Version=${base%.*}.$build" -o "$file" egressloom.wxs
    msiextract -C extracted "$file"
    for payload in egressloom.exe LICENSE offline.md; do
        cmp "$payload" "$(find extracted -type f -name "$payload")"
    done
)
mv -f "$stage/$file" "$out/$file"
printf 'Unsigned preview: %s/%s\n' "$out" "$file"

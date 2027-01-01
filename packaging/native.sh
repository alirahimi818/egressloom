#!/bin/sh
# Package the unified native preview, never the developer tree or user settings.
set -eu
umask 022
export LC_ALL=C
format=${1:?expected app, dmg, pkg, deb or rpm}
case "$(uname -s):$format" in
    Darwin:app|Darwin:pkg|Darwin:dmg) prefix=/usr/local ;;
    Linux:deb|Linux:rpm) prefix=/usr ;;
    *) echo "Unsupported native package on this host." >&2; exit 2 ;;
esac
out=${CARGO_TARGET_DIR:-target}
binary=$out/release/egressloom
identity=$("$binary" --version)
version=${identity#egressloom }
test "$version" != "$identity"
printf '%s\n' "$version" | grep -Eq '^[0-9]+[.][0-9]+[.][0-9]+(-(alpha|beta|rc)[.][0-9]+)?$'
"$binary" self-test
stage=$(mktemp -d "$out/package.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
trap 'exit 1' HUP INT TERM
root=$stage/root
mkdir -p "$root/bin" "$root/share/doc/egressloom"
install -m 755 "$binary" "$root/bin/egressloom"
install -m 644 LICENSE "$root/share/doc/egressloom/LICENSE"
for doc in offline client-lifecycle; do
    install -m 644 "docs/$doc.md" "$root/share/doc/egressloom/$doc.md"
done
if [ "$format" != pkg ]; then
    ui=$root/share/egressloom
    mkdir -p "$ui/panel" "$ui/brand" "$ui/packs/clients"
    "$binary" --panel
    install -m 644 panel/index.html panel/settings.css panel/panel.js panel/settings.js panel/results.js "$ui/panel/"
    install -m 644 brand/icon.svg "$ui/brand/"
    install -m 644 packs/clients/catalog.js "$ui/packs/clients/"
fi
if [ "$format" = deb ] || [ "$format" = rpm ]; then
    install -Dm644 packaging/linux/egressloom.desktop "$root/share/applications/egressloom.desktop"
    install -Dm644 brand/icon.svg "$root/share/icons/hicolor/scalable/apps/egressloom.svg"
fi
base=${version%%-*}
release=1
if [ "$version" != "$base" ]; then release=0.${version#*-}; fi
case "$format" in
    app)
        test ! -e "$out/EgressLoom.app"
        sh packaging/macos/image.sh "$root" "$version" "$stage/image"
        mv "$stage/image/EgressLoom.app" "$out/"
        exit 0
        ;;
    dmg)
        arch=$(uname -m)
        if lipo "$binary" -verify_arch arm64 x86_64; then arch=universal; fi
        file=egressloom-$version-$arch.dmg
        sh packaging/macos/image.sh "$root" "$version" "$stage/image" "$stage/$file"
        ;;
    pkg)
        # Keep prerelease receipts numerically ordered below final releases.
        case "$release" in
            0.alpha.*) build=1.${release##*.} ;;
            0.beta.*) build=2.${release##*.} ;;
            0.rc.*) build=3.${release##*.} ;;
            1) build=4.0 ;;
            *) exit 2 ;;
        esac
        file=egressloom-$version-$(uname -m).pkg
        pkgbuild --root "$root" --install-location "$prefix" --ownership recommended \
            --identifier com.github.alirahimi818.egressloom.cli --version "$base.$build" "$stage/$file"
        ;;
    deb)
        mv "$root/share/doc/egressloom/LICENSE" "$root/share/doc/egressloom/copyright"
        arch=$(dpkg --print-architecture)
        # Match the actual symbol floor instead of assuming the builder's glibc.
        glibc=$(readelf --version-info "$binary" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)
        test -n "$glibc"
        deb_version=$(printf '%s' "$version" | tr '-' '~')
        file=egressloom_${deb_version}_$arch.deb
        mkdir -p "$stage/deb/DEBIAN"
        mv "$root" "$stage/deb/usr"
        cat > "$stage/deb/DEBIAN/control" <<CONTROL
Package: egressloom
Version: $deb_version
Architecture: $arch
Recommends: xdg-utils
Section: utils
Priority: optional
Maintainer: Ali Rahimi <alirahimi818@gmail.com>
Depends: libc6 (>= ${glibc#GLIBC_}), libgcc-s1
Description: EgressLoom offline inspection and synthetic client checks
 Local CLI preview. No system proxy, service or live provider protection.
CONTROL
        dpkg-deb --root-owner-group --build "$stage/deb" "$stage/$file"
        ;;
    rpm)
        top=$(cd "$stage" && pwd -P)
        rpmbuild -bb --define "_topdir $top" --define "app_version $base" \
            --define "app_release $release" packaging/linux/egressloom.spec
        set -- "$stage"/RPMS/*/egressloom-*.rpm
        test "$#" -eq 1
        file=${1##*/}
        mv "$1" "$stage/$file"
        ;;
esac
mv -f "$stage/$file" "$out/$file"
printf 'Unsigned preview: %s/%s\n' "$out" "$file"

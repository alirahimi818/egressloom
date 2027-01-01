#!/bin/sh
# Package the unified native preview, never the developer tree or user settings.
set -eu
umask 022
export LC_ALL=C
format=${1:?expected pkg, deb or rpm}
case "$(uname -s):$format" in
    Darwin:pkg) prefix=/usr/local ;;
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
base=${version%%-*}
release=1
if [ "$version" != "$base" ]; then release=0.${version#*-}; fi
case "$format" in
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

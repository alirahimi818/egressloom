#!/usr/bin/env bash
# Release builds substitute the version and hashes before publication.
set -euo pipefail
main() {
    [[ $(uname -sm) == 'Linux x86_64' ]] || { echo 'Requires Linux x86_64.' >&2; return 1; }
    local version='@VERSION@' package digest
    local -a install elevate=()
    if command -v apt-get >/dev/null && command -v dpkg >/dev/null; then
        package=egressloom-linux-amd64.deb
        digest='@DEB@'
        install=(apt-get install -y)
    elif command -v dnf >/dev/null; then
        package=egressloom-linux-x86_64.rpm
        digest='@RPM@'
        install=(dnf install -y)
    else
        echo 'Requires APT or DNF.' >&2
        return 1
    fi
    if (( EUID != 0 )); then elevate=(sudo); fi
    work=$(mktemp -d)
    trap 'rm -rf -- "$work"' EXIT
    curl -qfsSL --proto '=https' --proto-redir '=https' \
        "https://github.com/alirahimi818/egressloom/releases/download/v$version/$package" -o "$work/$package"
    printf '%s  %s\n' "$digest" "$work/$package" | sha256sum --check -
    "${elevate[@]}" "${install[@]}" "$work/$package"
    /usr/bin/egressloom self-test
}
main

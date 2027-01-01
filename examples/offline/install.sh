#!/bin/sh
# Unsigned CLI preview. Operates only in the current user's trusted home.
set -eu
set -f
umask 077
export LC_ALL=C
unset CDPATH

fail() { printf '%s\n' "$1" >&2; exit 1; }
absent() { [ ! -e "$1" ] && [ ! -L "$1" ]; }
regular() { [ ! -L "$1" ] && [ -f "$1" ]; }

case "$#" in
    1) name=egressloom-offline ;;
    2) [ "$2" = egressloom ] || fail 'Unknown installation target.'; name=egressloom ;;
    *) fail 'Usage: sh install.sh install|uninstall [egressloom]' ;;
esac
case "$1" in install|uninstall) action=$1 ;; *) fail 'Usage: sh install.sh install|uninstall' ;; esac
[ "$(id -u)" != 0 ] || fail 'Run as a regular user, without sudo.'
case ${HOME:-} in /*) ;; *) fail 'An absolute HOME is required.' ;; esac
home=$HOME
while [ "${home%/}" != "$home" ]; do home=${home%/}; done
[ -d "$home" ] && [ ! -L "$home" ] || fail 'Expected a real home directory.'
bin=$home/.local/bin
target=$bin/$name
owner=$bin/.$name.owner
lock=$bin/.$name.lock
source_file=$(dirname "$0")/$name

for dir in "$home/.local" "$bin"; do
    if [ "$action" = install ] && absent "$dir"; then mkdir "$dir"; fi
    [ ! -L "$dir" ] && [ -d "$dir" ] || fail 'Expected a real installation directory.'
done

# Serialize cooperating installers; never reclaim an existing lock.
mkdir "$lock" || fail 'Installation lock exists or cannot be created.'
staged=$lock/$name
receipt=$lock/.$name.owner
cleanup() {
    trap '' HUP INT TERM
    # A signal between the two link/unlink operations can leave only our receipt.
    if absent "$target" && regular "$owner" && [ "$receipt" -ef "$owner" ]; then
        rm "$owner"
    fi
    for file in "$staged" "$receipt" "$lock/check"; do
        if regular "$file"; then rm "$file"; fi
    done
    rmdir "$lock"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

# Compare the binary's identity and contents, not just its name or version.
# The receipt detects local changes; it is not a publisher signature.
record() {
    if command -v sha256sum >/dev/null 2>&1; then
        digest=$(sha256sum < "$1")
    else
        digest=$(shasum -a 256 < "$1")
    fi
    metadata=$(ls -din "$1")
    # Globbing is disabled. Read inode, permissions and uid; ignore link count.
    # shellcheck disable=SC2086
    set -- $metadata
    printf '%s-v1 %s %s %s %s\n' "$name" "$1" "$2" "$4" "${digest%% *}"
}

if [ "$action" = install ]; then
    if ! absent "$target" || ! absent "$owner"; then
        fail 'Existing binary or receipt; refusing to overwrite.'
    fi
    regular "$source_file" || fail 'Missing or unsafe bundled executable.'
    cp "$source_file" "$staged"
    chmod 700 "$staged"
    result=$("$staged" self-test) || fail 'Offline self-test failed.'
    [ "$result" = 'Offline self-test passed: mask, display, denial. No network tested.' ] ||
        fail 'Unexpected offline self-test result.'
    record "$staged" > "$receipt"
    # Same-filesystem hard links publish complete files without replacing names.
    ln "$receipt" "$bin/"
    ln "$staged" "$bin/"
    printf 'Installed %s (preview only).\n' "$target"
else
    if ! regular "$target" || ! regular "$owner"; then
        fail 'Missing or unsafe binary or receipt.'
    fi
    record "$target" > "$lock/check"
    cmp -s "$lock/check" "$owner" || fail 'Binary or receipt changed; refusing removal.'
    ln "$owner" "$receipt"
    rm "$target"
    # The exit trap removes the linked receipt even on an interrupted uninstall.
    printf 'Uninstalled %s.\n' "$target"
fi

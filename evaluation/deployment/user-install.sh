#!/bin/sh
# Acceptance checks for a trusted, unpacked POSIX preview. Never use the caller's home.
set -eu
umask 077
case ${1-} in
    /*) bundle=$1 ;;
    *) echo "Usage: sh user-install.sh /absolute/path/to/unpacked-bundle" >&2; exit 2 ;;
esac
case "$#" in
    1) name=egressloom-offline ;;
    2) test "$2" = egressloom; name=egressloom ;;
    *) exit 2 ;;
esac
test -r "$bundle/install.sh"
test -x "$bundle/$name"
work=$(mktemp -d "${TMPDIR:-/tmp}/egressloom-user.XXXXXXXX")
work=$(cd "$work" && pwd -P)
trap 'rm -rf "$work"' EXIT
trap 'exit 1' HUP INT TERM
cd "$work"
home="$work/test home"
bin="$home/.local/bin"
active="$bin/$name"
marker="$bin/.$name.owner"
mkdir "$home"
printf 'preserve settings\n' > original
cp original "$home/.profile"

installer() {
    script=${2:-$bundle}/install.sh
    set -- "$1"
    if test "$name" = egressloom; then set -- "$1" "$name"; fi
    env -i HOME="$home" PATH=/usr/bin:/bin TMPDIR="$work" sh "$script" "$@"
}

refuse() {
    if installer "$1" "${3:-$bundle}" > refusal.log 2>&1; then
        echo "Unexpected success: $1 ($2)" >&2
        exit 1
    fi
    cmp original "$home/.profile"
}

absent() {
    test ! -e "$1"
    test ! -L "$1"
}

installed() {
    test -f "$active"
    test -x "$active"
    test ! -L "$active"
    test -f "$marker"
    test ! -L "$marker"
    cmp "$active" "$bundle/$name"
    cmp original "$home/.profile"
    result=$(env -i HOME="$home" PATH="$bin" "$name" self-test)
    test "$result" = 'Offline self-test passed: mask, display, denial. No network tested.'
}

# Install from an unrelated working directory without editing shell startup files.
installer install
installed
cp original "$bin/keep"
cp "$marker" owner
refuse install 'already installed'
installed
cmp owner "$marker"

# An owned filename alone is insufficient authority to remove a changed file.
mv "$active" saved
cp original "$active"
refuse replace 'changed executable'
refuse uninstall 'changed executable'
refuse install 'changed executable'
cmp original "$active"
cmp owner "$marker"
rm "$active"
ln -s "$work/saved" "$active"
refuse uninstall 'executable symlink to identical binary'
refuse install 'executable symlink'
test -L "$active"
cmp saved "$bundle/$name"
rm "$active"
mv saved "$active"

rm "$marker"
ln -s "$work/owner" "$marker"
refuse uninstall 'marker symlink'
refuse install 'marker symlink'
refuse replace 'marker symlink'
test -L "$marker"
cmp "$active" "$bundle/$name"
rm "$marker"
refuse uninstall 'unowned identical binary'
refuse install 'unowned identical binary'
absent "$marker"
cp owner "$marker"
installed
installer uninstall
absent "$active"
absent "$marker"
refuse uninstall 'already removed'
cmp original "$bin/keep"
test "$(ls -A "$bin")" = keep

# Neither a successful exit alone nor the expected text alone is sufficient.
bad="$work/bad bundle"
mkdir "$bad"
cp "$bundle/install.sh" "$bad/"
for status in 0 1; do
    message='unexpected output'
    if test "$status" = 1; then
        message='Offline self-test passed: mask, display, denial. No network tested.'
    fi
    printf '#!/bin/sh\necho "%s"\nexit %s\n' "$message" "$status" > "$bad/$name"
    chmod 700 "$bad/$name"
    refuse install "invalid self-test (exit $status)" "$bad"
    test "$(ls -A "$bin")" = keep
    cmp original "$bin/keep"
done

# A second complete cycle must work with existing unrelated files.
installer install
installed
# A staged success followed by an installed failure restores both original inodes.
ln "$active" previous
ln "$marker" previous-owner
cat > "$bad/$name" <<'SCRIPT'
#!/bin/sh
case "$0" in *.lock/*) ;; *) exit 1 ;; esac
echo 'Offline self-test passed: mask, display, denial. No network tested.'
SCRIPT
refuse replace 'installed self-test failure' "$bad"
test "$active" -ef previous
test "$marker" -ef previous-owner
installed
absent "$bin/.$name.lock"
rm previous previous-owner

# Exercise an explicit update and return to the original trusted bundle.
printf '%s\n' '#!/bin/sh' 'echo "Offline self-test passed: mask, display, denial. No network tested."' > "$bad/$name"
installer replace "$bad"
cmp "$active" "$bad/$name"
installer replace
installed
absent "$bin/.$name.lock"

# Change bytes without replacing the inode or altering permissions. Restore
# in place so the original receipt can authorize a legitimate uninstall.
ln "$active" identity
cp "$marker" owner
printf 'changed' >> "$active"
cp "$active" altered
refuse uninstall 'same-inode content change'
test "$active" -ef identity
cmp altered "$active"
cmp owner "$marker"
absent "$bin/.$name.lock"
cat "$bundle/$name" > "$active"
test "$active" -ef identity
rm identity
installer uninstall
cmp original "$home/.profile"
cmp original "$bin/keep"
test "$(ls -A "$bin")" = keep

# Both a foreign regular file and a dangling symlink count as collisions.
cp original "$active"
refuse install 'foreign binary'
cmp original "$active"
absent "$marker"
rm "$active"
ln -s "$work/missing" "$active"
refuse install 'dangling symlink'
test -L "$active"
absent "$work/missing"
absent "$marker"

# Parent links must not redirect an installation outside the selected home.
home="$work/second home"
mkdir "$home" "$work/outside"
cp original "$home/.profile"
ln -s "$work/outside" "$home/.local"
refuse install 'linked .local'
test -L "$home/.local"
test -z "$(ls -A "$work/outside")"
rm "$home/.local"
mkdir "$home/.local"
ln -s "$work/outside" "$home/.local/bin"
refuse install 'linked bin'
test -L "$home/.local/bin"
test -z "$(ls -A "$work/outside")"
echo 'User install: two cycles, self-test failures, content changes, settings, collisions and link refusals passed.'

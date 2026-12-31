#!/bin/sh
# Lab only: single writer, trusted local binaries, disposable same-volume prefix.
# A pending backup is the recovery marker until the new binary passes its probe.
set -eu
test -n "$1"
test -f "$1/.egressloom-upgrade-fixture"
probe=$(dirname "$0")/probe.sh
active="$1/egressloom-offline"
staged="$1/candidate"
backup="$1/pending"

recover() {
    if test -f "$backup"; then
        if test "$active" -ef "$backup"; then
            rm "$backup"
        else
            mv -f "$backup" "$active"
        fi
    fi
    rm -f "$staged"
}

case "$2" in
    recover) recover ;;
    prepare)
        recover
        cp "$3" "$staged"
        if ! sh "$probe" "$staged"; then
            recover
            exit 1
        fi
        ln "$active" "$backup"
        ;;
    activate)
        test "$active" -ef "$backup"
        mv -f "$staged" "$active"
        ;;
    verify)
        test -f "$backup"
        test ! -e "$staged"
        if ! sh "$probe" "$active"; then
            recover
            exit 1
        fi
        rm "$backup"
        ;;
    *) exit 2 ;;
esac

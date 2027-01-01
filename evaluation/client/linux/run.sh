#!/bin/sh
set -eu
umask 077
mkdir "$HOME" "$HOME/bundle"
tar -xzf preview.tar.gz -C "$HOME/bundle"
sh evaluation/deployment/user-install.sh "$HOME/bundle"
sh evaluation/deployment/check-archive.sh preview.tar.gz
for client in claude codex opencode; do
    python3 evaluation/client/native.py target/debug/examples/client "$client"
    python3 evaluation/client/native.py target/debug/examples/client "$client" --wrong-ca
done
for client in codex opencode; do
    python3 evaluation/client/portable.py target/debug/examples/client \
        --doctor /usr/local/bin/egressloom-doctor --client "$client"
done
python3 evaluation/client/cancellation.py
python3 evaluation/client/rollback.py
python3 evaluation/client/tls.py
python3 evaluation/client/codex_retry.py --tls
python3 evaluation/client/opencode_retry.py --tls
# Use the locked CLI dependency, not an on-demand tool download.
set -- /fixture/node_modules/@openai/codex-linux-*/vendor/*/codex-path/rg
test "$#" -eq 1 && test -x "$1" || exit 1
export PATH="${1%/*}:$PATH"
python3 evaluation/client/tools.py --tls
python3 evaluation/client/order.py
python3 evaluation/client/codex_faults.py
python3 evaluation/client/faults.py

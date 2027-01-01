#!/bin/sh
# Send only fixture inputs to Docker; never mount the checkout at runtime.
set -eu
cd "$(dirname "$0")/../../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
COPYFILE_DISABLE=1 tar -cf "$work/context.tar" Cargo.toml Cargo.lock LICENSE src packs \
    examples/client examples/offline docs/offline.md evaluation/deployment/probe.sh evaluation/deployment/check-archive.sh evaluation/deployment/transaction.sh evaluation/deployment/user-install.sh \
    evaluation/client/*.py evaluation/client/bundle/*.py evaluation/client/bundle/check.sh evaluation/client/linux/Dockerfile evaluation/client/linux/run.sh \
    evaluation/client/linux/package*.json
mkdir "$work/input"
tar -xf "$work/context.tar" -C "$work/input"
docker build --target "${1:-rehearsal}" --iidfile "$work/id" -f "$work/input/evaluation/client/linux/Dockerfile" "$work/input"
docker run --rm --network none --read-only --tmpfs /tmp:mode=1777,exec,size=512m \
    --cap-drop ALL --security-opt no-new-privileges "$(cat "$work/id")"

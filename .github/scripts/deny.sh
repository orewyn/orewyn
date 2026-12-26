#!/bin/sh
# Runs cargo deny over each lock file that git holds, with the root deny.toml:
# deny.sh bans licenses sources. With no check named it runs them all.
set -eu
cd "$(dirname "$0")/../.."

status=0
for lock in $(git ls-files -- Cargo.lock '*/Cargo.lock'); do
    echo "== $lock"
    # --locked: check what is committed, not what cargo would resolve now.
    cargo deny --locked --manifest-path "${lock%.lock}.toml" --config "$PWD/deny.toml" check "$@" || status=1
done
exit "$status"

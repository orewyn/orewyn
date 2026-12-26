#!/bin/sh
# Drops from the target folders what no build reads, before they go into the
# cache. For each crate, rustc keeps the state of its last build and of the one
# before, and starts only from the last.
set -eu

find target test/plugins/target -type d -name incremental -prune 2>/dev/null |
    while read -r folder; do
        find "$folder" -mindepth 2 -maxdepth 2 -type d -name 's-*'
    done | sort -r | awk -F / '
        # The names sort by time. A folder that ends in "-working" was never finished.
        { crate = $0; sub("/[^/]*$", "", crate) }
        /-working$/ || kept[crate]++
    ' | xargs -r -d '\n' rm -rf

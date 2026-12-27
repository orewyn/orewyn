#!/bin/sh
# Drops from the target folders what no build reads, before they go into the
# cache. For each crate, rustc keeps the state of its last build and of the one
# before, and starts only from the last. A crate whose dependencies or features
# changed gets a new folder, and the old one stays: it goes when it is six hours
# older than the newest. A crate that nothing changed for so long loses its state
# too, which its next build makes again.
set -eu

find target test/plugins/target -type d -name incremental -prune 2>/dev/null |
    while read -r folder; do
        find "$folder" -mindepth 2 -maxdepth 2 -type d -name 's-*' -printf '%T@ %p\n'
    done | sort -rn | awk '
        { time = $1; sub("^[^ ]* ", ""); crate = $0; sub("/[^/]*$", "", crate) }
        # A folder that ends in "-working" was never finished.
        !/-working$/ && !kept[crate] { if (!newest) newest = time; if (newest - time < 21600) { kept[crate] = 1; next } }
        { print }
    ' | xargs -r -d '\n' rm -rf

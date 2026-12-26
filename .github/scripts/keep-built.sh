#!/bin/sh
# Tells cargo what differs from the commit whose build came from the cache:
# keep-built.sh <name of the cache, which ends in the commit>. Cargo compares the
# times of files, and a checkout gives every file the time of now. So the files
# that are the same get an old time, and only the others are compiled again.
set -eu

commit=${1##*-}
changed=$(mktemp)
if ! git diff --name-only --no-renames --diff-filter=d -z "$commit" HEAD > "$changed"; then
    echo "no commit '$commit' to compare with: everything is compiled again"
    exit 0
fi
git ls-files -z | xargs -0 touch --no-dereference --date=2020-01-01
xargs -0 --no-run-if-empty touch --no-dereference < "$changed"

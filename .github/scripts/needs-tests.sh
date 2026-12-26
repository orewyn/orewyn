#!/bin/sh
# Reads changed paths, one on each line, and says whether they need the tests:
# true, unless every path is a document or agent file that no test reads.
set -eu

while read -r path; do
    case "$path" in
    docs/guides/* | docs/reference/*) echo true && exit ;;
    docs/* | .claude/* | .github/ISSUE_TEMPLATE/* | LICENSE) ;;
    *) echo true && exit ;;
    esac
done
echo false

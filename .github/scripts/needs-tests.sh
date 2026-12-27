#!/bin/sh
# Reads changed paths, one on each line, and says whether they need the tests:
# true, unless every path is a document or agent file that no test reads.
set -eu

tests=false
# Every line is read: a writer that is cut off fails the step under `pipefail`.
while read -r path; do
    case "$path" in
    docs/guides/* | docs/reference/*) tests=true ;;
    docs/* | .claude/* | .github/ISSUE_TEMPLATE/* | LICENSE) ;;
    *) tests=true ;;
    esac
done
echo "$tests"

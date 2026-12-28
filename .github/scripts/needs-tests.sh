#!/bin/sh
# Reads changed paths, one on each line, and says what they need: the tests,
# unless every path is a document or agent file that no test reads, and the
# examples (the doc tests, the compile errors of the SDK, the templates and the
# skill examples), unless every path is one that only tests read. A path that no
# rule knows needs both.
set -eu

tests=false
examples=false
# Every line is read: a writer that is cut off fails the step under `pipefail`.
while read -r path; do
    case "$path" in
    docs/guides/sdk/* | crates/orewyn-sdk/*) tests=true examples=true ;;
    docs/guides/* | docs/reference/*) tests=true ;;
    docs/* | .claude/* | .github/ISSUE_TEMPLATE/* | LICENSE) ;;
    .github/* | bench/* | test/* | crates/*/benches/* | crates/*/tests/* | crates/*/tests.rs) tests=true ;;
    *) tests=true examples=true ;;
    esac
done
echo "tests=$tests"
echo "examples=$examples"

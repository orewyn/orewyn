#!/bin/sh
# Reads changed paths, one on each line, and says which jobs a run needs for them:
# needed-jobs.sh <event>, with the name that GitHub gives the event.
#
# A pull request always needs Lint. It needs the tests, unless every path is a
# document or agent file that no test reads, and the examples (the doc tests, the
# compile errors of the SDK, the templates and the skill examples), unless every
# path is one that only tests read. A path that no rule knows needs all of them.
#
# The merge queue and main need nothing for a change without code: its pull request
# ran what reads it (ADR-2742). For another change the queue runs everything,
# unless no test reads it.
set -eu

event=$1
lint=true
tests=false
examples=false
code=false
# Every line is read: a writer that is cut off fails the step under `pipefail`.
while read -r path; do
    case "$path" in
    *.md | docs/* | .github/ISSUE_TEMPLATE/* | LICENSE) ;;
    *) code=true ;;
    esac
    case "$path" in
    docs/guides/sdk/* | crates/orewyn-sdk/*) tests=true examples=true ;;
    docs/guides/* | docs/reference/*) tests=true ;;
    docs/* | .claude/* | .github/ISSUE_TEMPLATE/* | LICENSE) ;;
    .github/* | bench/* | test/* | crates/*/benches/* | crates/*/tests/* | crates/*/tests.rs) tests=true ;;
    *) tests=true examples=true ;;
    esac
done

case "$event" in
pull_request) ;;
merge_group)
    if [ "$code" = false ]; then
        lint=false tests=false examples=false
    elif [ "$tests" = true ]; then
        examples=true
    fi
    ;;
push)
    if [ "$code" = false ]; then tests=false examples=false; fi
    lint=$tests
    ;;
# Once a night, and by hand.
*) tests=true examples=true ;;
esac
echo "lint=$lint"
echo "tests=$tests"
echo "examples=$examples"

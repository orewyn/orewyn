#!/bin/sh
# Refuses a test run that is wider than the changed files (ADR i0479): a
# `cargo test` or `cargo nextest run` that names no test, or the whole
# workspace. The hook gets the tool call as JSON.
command=$(jq -r '.tool_input.command // empty' 2>/dev/null) || exit 0

# One line for each command of the shell line, then only the test runs.
runs=$(printf '%s\n' "$command" | sed 's/&&/\n/g; s/[;|&]/\n/g' |
    grep -E '^[[:space:]]*([A-Za-z_]+=[^ ]* +)*cargo +(\+[^ ]+ +)?(test|nextest +run)([[:space:]]|$)' |
    grep -v 'OREWYN_FULL_CHECK=')
[ -n "$runs" ] || exit 0

printf '%s\n' "$runs" | while read -r run; do
    named=
    skip=
    words=${run#*cargo }
    set -f
    for word in $words; do
        case $skip$word in
        --workspace | --all) named=; break ;;
        skip*) skip= ;;
        -E | --filterset) named=1; skip=skip ;;
        '>' | '>>' | -p | --package | --test | --bin | --features | --profile | --target | -j | --manifest-path | --test-threads) skip=skip ;;
        -* | +* | test | nextest | run | *'>'*) ;;
        *) named=1 ;;
        esac
    done
    [ -n "$named" ] || exit 1
done && exit 0

echo "That runs more than the tests of your change. Run: cargo xtask check --changed" >&2
echo "For one test, name it: cargo nextest run -p <crate> <filter>" >&2
exit 2

#!/bin/sh
# Refuses a test run that is wider than the tests of the change (ADR i1762): a
# `cargo test` or `cargo nextest run` that names no test or takes the whole
# workspace, and a `cargo xtask check` that runs tests (no `--fast`). The hook
# gets the tool call as JSON.
command=$(jq -r '.tool_input.command // empty' 2>/dev/null) || exit 0

refuse() {
    echo "That runs more than the tests you wrote. Lint with: cargo xtask check --changed --fast" >&2
    echo "Run your new test by name: cargo nextest run -p <crate> --test <target> <name>" >&2
    exit 2
}

# One line for each command of the shell line.
commands=$(printf '%s\n' "$command" | sed 's/&&/\n/g; s/[;|&]/\n/g' | grep -v 'OREWYN_FULL_CHECK=')

# `cargo xtask check` without `--fast` runs tests.
printf '%s\n' "$commands" |
    grep -E '^[[:space:]]*(timeout +[^ ]+ +)?([A-Za-z_]+=[^ ]* +)*cargo +xtask +check([[:space:]]|$)' |
    grep -qvE -e '--fast([[:space:]]|$)' && refuse

# Then only the test runs.
runs=$(printf '%s\n' "$commands" |
    grep -E '^[[:space:]]*(timeout +[^ ]+ +)?([A-Za-z_]+=[^ ]* +)*cargo +(\+[^ ]+ +)?(test|nextest +run)([[:space:]]|$)')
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

refuse

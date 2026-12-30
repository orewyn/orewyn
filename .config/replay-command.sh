#!/bin/sh
# nextest runs every test through this script (nextest.toml, ADR-3262): it runs
# the test and, when it fails, prints the command that runs it again.

# A test that runs too long gets SIGTERM, and so does this script: stay to print.
trap : TERM

"$@"
status=$?
if [ "$status" -ne 0 ]; then
    package=${NEXTEST_BINARY_ID%%::*}
    case "$NEXTEST_BINARY_ID" in
    *::bin/*) target="--bin ${NEXTEST_BINARY_ID##*/}" ;;
    *::*) target="--test ${NEXTEST_BINARY_ID#*::}" ;;
    *) target=--lib ;;
    esac
    echo "run this test again with: PROPTEST_RNG_SEED=${PROPTEST_RNG_SEED:-0} cargo nextest run -p $package --all-features $target -E 'test(=$NEXTEST_TEST_NAME)'" >&2
fi
exit "$status"

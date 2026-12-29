#!/bin/sh
# Prints how cargo builds in a job, as lines for GITHUB_ENV: build-env.sh lint,
# build-env.sh tests, or nothing after it for a job that starts from no build. A
# job that starts from a build of main needs what that build had, or cargo
# compiles everything again.
set -eu

echo CARGO_TERM_COLOR=always
# Twice the processors of a runner (ADR-2713), as WORKERS in the plan of the shards.
echo NEXTEST_TEST_THREADS=8

case "${1:-}" in
"") ;;
lint)
    echo CARGO_PROFILE_DEV_DEBUG=0
    echo CARGO_INCREMENTAL=0
    ;;
tests)
    echo CARGO_PROFILE_DEV_DEBUG=0
    # The tests run three times as fast on optimised libraries. The `orewyn` crate
    # stays as it is (Cargo.toml, ADR-2704).
    echo CARGO_PROFILE_DEV_OPT_LEVEL=1
    # Every job that starts from this build downloads all of it, and every shard the
    # test programs. The compiler's state would more than double the first, and
    # names in the programs the second (ADR-2675).
    echo CARGO_INCREMENTAL=0
    echo CARGO_PROFILE_DEV_STRIP=symbols
    # Without link-time optimisation the plugins compile again in seconds.
    echo CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
    echo CARGO_PROFILE_RELEASE_LTO=off
    ;;
*)
    echo "build-env.sh does not know the build $1" >&2
    exit 1
    ;;
esac

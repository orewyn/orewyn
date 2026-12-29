# ADR-2713. A runner runs two tests for each processor

## Context

[ADR-0799](ADR-0799-a-runner-runs-one-test-for-each-processor.md) went back to one test for each processor, because more of them waited for processors and failed, and says that a test must first use less processor time. On optimised libraries ([ADR-2704](ADR-2704-the-tests-on-github-run-on-optimised-libraries.md)) a typical test takes 12 seconds and uses a processor for 2.

## Decision

The check workflow sets `NEXTEST_TEST_THREADS` to 8 on its runners of four processors, and the plan of the shards counts with 8. This supersedes ADR-0799. A local run, which is not optimised, keeps nextest's default of one for each processor.

## Consequences

The same 40 random integration tests took 51 seconds instead of 89. With 16 at once they took 33 seconds and one failed, so 8 leaves room for a slower runner. A test that must not share the machine says so in `.config/nextest.toml`.

# ADR-2704. The tests on GitHub run on optimised libraries

## Context

Processor time limits the integration tests: a typical one used 11 seconds of it, most of them to start an instance in an unoptimised build. Only the nightly run optimised, and only the `orewyn` crate ([ADR-0387](ADR-0387-dev-builds-are-not-optimised.md)), while most of the work has moved to other crates.

## Decision

- The jobs that build tests on GitHub set `CARGO_PROFILE_DEV_OPT_LEVEL=1`, for every kind of run, because they share the build that main keeps.
- `Cargo.toml` keeps the `orewyn` crate at `opt-level = 0`. It holds the integration tests, and optimising it too saved 2 of 24 seconds and cost 5 more minutes of build.
- A local build optimises nothing new: ADR-0387 holds there.

## Consequences

Twelve typical tests take 24 seconds instead of 44, and 42 seconds of processor time instead of 129. A build from nothing takes 13 minutes instead of 5 on the same machine. Without incremental state ([ADR-2675](ADR-2675-the-build-of-main-holds-no-incremental-state.md)), a build after a change to the kernel takes 2 minutes 54 seconds instead of 2 minutes 3. A test can pass on GitHub and be too slow locally, or depend on time in a way that only one of the two shows. That is a bug in the test.

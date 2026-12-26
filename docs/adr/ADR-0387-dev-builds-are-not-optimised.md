# ADR-0387. Dev builds do not optimise the orewyn crate

## Context

Optimising the `orewyn` crate, which holds the vanilla code, multiplies the time of a test build.

## Decision

- A dev build does not optimise `orewyn`.
- The full check passes `--config profile.dev.package.orewyn.opt-level=2`.

## Consequences

- A test that generates a world is slow without that `--config`. Such a test waits with `GENERATED` of `tests/it/common/worlds.rs`, a limit of 2 minutes that only ends a hang.

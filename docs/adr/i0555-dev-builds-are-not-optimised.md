# i555. Dev builds do not optimise the orewyn crate

Status: accepted (changes [ADR 0370](0370-served-chunks-are-decorated-once-in-a-colour-order.md))

## Context

[ADR 0370](0370-served-chunks-are-decorated-once-in-a-colour-order.md) optimised `orewyn-vanilla` in dev builds. Since [ADR i0313](i0313-four-crates.md) that code is a module of `orewyn`, and the setting optimised the whole crate. On 4 cores the `orewyn` library and integration tests then took about 9 minutes to compile, against 2 min 43 s without optimisation.

## Decision

- A dev build does not optimise `orewyn`.
- The full check passes `--config profile.dev.package.orewyn.opt-level=2`, so it compiles and runs as before.

## Consequences

- A thread's first test build takes minutes less.
- A test that generates a world is slow in a thread's run: the 131 world generation tests take about 3 minutes, against 34 s optimised. Pass the `--config` above to a run that repeats them.
- Such a test waits with `GENERATED` of `tests/it/common/worlds.rs`, a limit of 2 minutes that only ends a hang: the 30 seconds of the flat worlds are too short for an unoptimised generator.

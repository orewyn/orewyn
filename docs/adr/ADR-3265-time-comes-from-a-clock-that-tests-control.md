# ADR-3265. Time comes from a clock that tests control

## Context

Code reads the time of the operating system in hundreds of places, so a test that depends on time waits in real time and fails on a busy machine. The calls cannot all move in one change while other work goes on.

## Decision

- `orewyn::clock::Clock` gives the monotonic and the wall time. Code gets a clock from the instance. `SystemClock` follows tokio's paused time, and a test moves a `ManualClock` by hand.
- The clock lives in `orewyn-model`, which the crates that read the time depend on.
- `cargo xtask check` refuses `Instant::now`, `SystemTime::now`, `thread::sleep`, `tokio::time::sleep`, `sleep_until` and `.elapsed()` in `crates/`. What needs them for good is in `standards/clock/allowed`, with its reason.
- The calls that main had are counted by file in `standards/clock/old/`. The counts only go down, as for the fixed waits ([ADR-3110](ADR-3110-a-list-of-fixed-waits-takes-what-main-has.md)).

## Consequences

- The check reads tokens and not types, so an `elapsed()` that reads no clock counts too, and a renamed import is not seen.
- A sleep that stays gets a function in the clock module, added with its first user.
- Until the lists are empty, some code does not follow the clock of a test.

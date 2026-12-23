# 0365. The full check requires every vanilla recording

Status: accepted (extends [ADR 0310](0310-parity-replays-vanillas-decoration-order.md) and [ADR 0360](0360-check-what-changed-and-watch-main.md))

## Context

A test that compares with vanilla needs a recording that is never committed, so without one it says so and passes. nextest shows nothing from a passing test. `nether_vanilla_save` failed on main and passed for every thread that had no recording. [ADR 0310](0310-parity-replays-vanillas-decoration-order.md) made a missing `terrain` or `features` recording a failure of the full check; the other recordings still skipped.

## Decision

- Every test that needs a recording skips through `recordings::skip` (`crates/loam-storage/tests/it/common/recordings.rs`, which `loam-server` includes), for the `terrain`, `features` and `structures` sets, the entity files and the upgraded worlds. Under `LOAM_PARITY_REQUIRE=1`, which the full `cargo xtask check` sets, it fails and names the command.
- `cargo xtask check` fails on a test that prints its own skip for a recording.
- `cargo test` and `cargo xtask check --changed` still skip.

## Consequences

- The machine that runs the full check records all of them once: `reference-chunks --accept-eula --quick` for each dimension, the whole `structures` sets, `--entities`, and `reference-upgrades --accept-eula`. A full check there fails until it has.
- A pass of the full check means that every comparison with vanilla ran.

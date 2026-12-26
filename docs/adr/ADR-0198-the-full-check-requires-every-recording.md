# ADR-0198. The full check requires every vanilla recording

## Context

A vanilla recording is never committed, so a test without one passes and nextest shows nothing of it, which hides failures.

## Decision

- Every test that needs a recording skips through `recordings::skip` (`crates/orewyn/tests/it/common/recordings.rs`). Under `OREWYN_PARITY_REQUIRE=1`, which the full `cargo xtask check` sets, it fails and names the command.
- `cargo xtask check` fails on a test that prints its own skip for a recording.
- Other test runs skip.

## Consequences

The machine that runs the full check records every set once, and the full check fails there until it has.

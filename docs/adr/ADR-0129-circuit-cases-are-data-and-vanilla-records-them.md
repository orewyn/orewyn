# ADR-0129. Circuit cases are data, and vanilla records them

## Context

The expected states on each tick must come from vanilla, and the cases must run against any engine.

## Decision

A case is a JSON file: blocks, inputs per tick, what to watch and the number of ticks. `cargo xtask behaviour-record` runs the vanilla server with frozen ticks, steps them one at a time and writes the recordings, with the facts of each block state that the test world needs ([ADR-0104](ADR-0104-recorded-vanilla-results-as-test-data.md)). The test compares the two.

## Consequences

The commit checks need no vanilla server. A changed case needs a new recording.

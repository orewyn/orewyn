# ADR-0048. Scenarios and behaviours are data files

## Context

Developers write and review what simulated players do, so it is data, not code.

## Decision

- Scenarios are `bench/scenarios/<name>.toml` and behaviours `bench/behaviours/<name>.toml`, both with `format = 1`.
- `count` is a number or an expression of `size` with integers, `+` and `*`.
- Arrival patterns: `at-once`, `ramp` over a number of ticks, `seeded-jitter` within a window.
- Behaviour steps are a fixed list: `join`, `leave`, `ping`, `wait`, `send`, `move`, `repeat`. `ponytail:` not a scripting language; add a step when one is needed.
- A player's schedule is a pure function of the scenario, the seed, the size and the player's index, with one SplitMix64 stream for each player. The report prints a hash of all schedules ([ADR-0054](ADR-0054-the-stable-hash.md)).
- Each player is one async task, and a failure ends that player only. A median slip of a step against its tick over 5 ms, or a 99th percentile over 25 ms, makes the run invalid: never a pass or a fail.

## Consequences

Adding a scenario is adding a file.

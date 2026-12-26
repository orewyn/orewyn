# ADR-0417. The arena of the harness is a flat world, built by the console

## Context

A mob is tested by where it walks, which needs a floor, walls, mobs and an observation of where they are, and a failed run must still replay.

## Decision

- `Scenario::arena` configures every world, unless the scenario configures it otherwise, as `orewyn:flat` (stone up to `y = 63`, no structures) with `vanilla:physics`. A scenario builds on it and makes mobs with console commands. The harness has no generator or block builder.
- A player that `watch_entities` names records each entity that is no player when the mark of a step's last tick arrives, so the record does not depend on the speed of the machine. It is opt-in, because positions make a log larger and more fragile.

## Consequences

- A replay needs nothing from the harness.
- A scenario cannot place a single block without a command.
- A test asserts where a mob was at the ends of steps, three ticks apart, to a tenth of a block.

# ADR-0225. Fire follows vanilla's rules, from extracted odds

## Context

Fire needs how readily each block catches and burns, which vanilla keeps in private maps, block properties and data files.

## Decision

- `cargo xtask extract-data` writes the odds and `ignitedByLava` into `reports/behaviour.json`; no table is copied into the source. The `infiniburn` tags of the dimension types and the biomes with `increased_fire_burnout` are read from vanilla's data.
- `BlockView` gives `dimension_type`, because `infiniburn` depends on it. `vanilla:blocks` learns the biome IDs when it is made.
- Everything fire does to another block is a change, so that a plugin can protect a build ([ADR-0359](ADR-0359-world-block-events.md)). A flame aging and going out are not events.
- Every world burns as on normal difficulty. Fire ticks only within the simulation distance. The game rule `fire_spread_radius_around_player` at 0 stops fire.

## Consequences

- A positive radius of that rule does not limit fire further: it burns wherever blocks tick.
- The random numbers are not vanilla's ([ADR-0188](ADR-0188-scheduled-and-random-ticks.md)), so tests compare the outcomes that a tick can have.
- `vanilla:blocks` refuses data without the odds. A player lights fire only within reach and in a game mode that builds, and the limit of scheduled ticks in one tick bounds it.

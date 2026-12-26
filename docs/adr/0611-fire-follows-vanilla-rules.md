# 0611. Fire follows vanilla's rules, from extracted odds

Status: accepted; TNT burns since [ADR i0202](i0202-explosions.md)

## Context

Fire needs how readily each block catches and burns, whether lava lights it, where fire burns for ever and where it burns out faster. Vanilla keeps the first in two private maps of `FireBlock`, and the rest in block properties and data files. It also reads the difficulty, the weather and a game rule, none of which orewyn has.

## Decision

- `cargo xtask extract-data` writes the odds and `ignitedByLava` into `reports/behaviour.json`; no table is copied into the source. The `infiniburn` tags of the dimension types and the biomes with `increased_fire_burnout` are read from vanilla's data.
- `BlockView` gains `dimension_type`, because `infiniburn` depends on it. `vanilla:blocks` learns the biome IDs when it is made.
- Everything fire does to another block is a change with the cause spread, burning a block away included, so that a plugin that cancels `orewyn:block/spread` protects a build from fire and lava. A flame aging and going out are not events. [ADR i0512](i0512-world-block-events.md) gives these changes the causes burn and ignite instead of spread.
- Until the settings exist: normal difficulty, no rain, and no game rule that turns fire off. Fire ticks only within the simulation distance. TNT does not burn until it can be primed (combat milestone).

## Consequences

- Data extracted before this change has no odds; `vanilla:blocks` refuses it and says to run `cargo xtask extract-data`.
- The random numbers are not vanilla's ([ADR 0281](0281-scheduled-and-random-ticks.md)), so tests compare the outcomes that a tick can have.
- The six questions of the [security standards](../design/security.md): no new packet handler, host import, file from outside, listener, queue or config key. A player lights fire only within reach and in a game mode that builds. Fire is bounded by the limit of scheduled ticks in one tick.

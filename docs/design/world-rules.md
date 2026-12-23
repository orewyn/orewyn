# World rules

Game rules, weather, sleeping and the world border are the module `orewyn_vanilla::rules` ([ADR 0185](../adr/0185-the-world-rules-crate.md)). It holds state and makes decisions; the server applies them. The wiring into the tick, the packets and the commands is not built yet: it is part of [0.5.2](../milestones/0.5.2.md). The day cycle belongs to [0.2.4](../milestones/0.2.4.md).

## Game rules

One typed registry holds every rule of vanilla 26.4.1 with its ID, category, type, default and bounds ([ADR 0186](../adr/0186-the-game-rule-registry.md)). A typed key (`KEEP_INVENTORY`, `RANDOM_TICK_SPEED`) reads a value of the right type. A change returns a `RuleChange`, which the host hands on as an event.

## Weather

`Weather` is the saved state: a clear time, a rain time, a thunder time and two flags. While `advance_weather` holds, each tick counts the timers down and draws new ones. `WeatherLevels` belong to a dimension with a sky, no ceiling and that is not the End; they fade by 0.01 a tick. It rains above a rain level of 0.2 and thunders when thunder times rain is above 0.9. `tick` returns what moved, for the packets to players.

A loaded chunk can be struck (one in 100,000 each thunder tick) and gets a snow and ice tick with one chance in 48, `random_tick_speed` times. Each decision takes the few facts it needs (a heightmap height, the block light, whether a neighbour is water) and returns what to do.

Vanilla draws these from unseeded generators, so there is no seed to match. orewyn takes a seeded generator and draws in vanilla's order, so a run can be repeated.

## Sleeping

`Sleepers` counts active players, sleepers and players asleep for 100 ticks. It is a sum, so each region counts its own and one global task of the world adds them up. The night is skipped when both sleeper counts reach `players_sleeping_percentage` of the active players, rounded up and at least one. The skip wakes everyone, moves the clock if `advance_time` holds, and ends rain if `advance_weather` holds.

## World border

A square around a centre, with a size that can change over ticks. While it moves, its edges are where they were a tick ago, as in vanilla. A player whose box leaves it is hurt once past the safe zone. The warning distance and time are sent to the client, which draws the warning.

## Where they are saved

As vanilla 26.4.1 does, in gzip NBT `{data, DataVersion}` files, read and written by `orewyn_storage::anvil` ([ADR 0187](../adr/0187-world-rules-are-saved-as-vanilla-does.md)):

| State | File | One for each |
|---|---|---|
| Game rules | `data/minecraft/game_rules.dat` | save |
| Weather | `data/minecraft/weather.dat` | save |
| World border | `dimensions/<namespace>/<path>/data/minecraft/world_border.dat` | dimension |

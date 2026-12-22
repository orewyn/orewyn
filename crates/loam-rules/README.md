# loam-rules

Purpose: the vanilla rules that hold for a whole world: game rules, the weather cycle, sleeping and the world border ([design](../../docs/design/world-rules.md), [ADR 0185](../../docs/adr/0185-the-world-rules-crate.md)). Plain state and pure decisions: no I/O, no threads, no packets, no plugin host, and no allocation.

Public API:

- `game_rules`: `GameRule` (every rule of 26.4.1: ID, category, type, default, bounds), the typed keys such as `KEEP_INVENTORY` and `RANDOM_TICK_SPEED`, and `GameRules`, the values of a world. `set` returns a `RuleChange`, the change event.
- `weather`: `Weather` (the saved timers), `WeatherLevels` and `tick` (the fading levels and what players are told), `is_lightning_tick`, `lightning_target`, `skeleton_trap`, `precipitation`, `is_raining_at`, `freezes`, `snow_layers`, `is_precipitation_tick` and `BlockRandom`.
- `sleep`: `Sleepers` (counted by region, added up for the world) and `NightSkip`.
- `border`: `Border` (size, centre, change over ticks, warning values, damage), `Bounds` (containment) and `BorderSettings` (what is saved).

`loam-anvil` saves and loads `GameRules`, `Weather` and `Border`.

Randomness comes from a `loam_vanilla_gen::random::RandomSource` that the caller seeds. The temperature of a biome is `loam_vanilla_gen::biome::BiomeTemperature`.

Not here: the day cycle and the `time` command (0.2.4), commands, and applying any decision to blocks, entities or players.

Tests: unit tests for each rule, and `tests/vanilla_reference.rs`, which compares the game rule table, the sleeper count and a border trace with what the vanilla classes said. `xtask/java/WorldRulesOracle.java` records `tests/data/`; its header has the command ([ADR 0133](../../docs/adr/0133-recorded-vanilla-results-as-test-data.md)).

Depends on `loam-vanilla-gen` only. Must not depend on the protocol, the kernel or the host.

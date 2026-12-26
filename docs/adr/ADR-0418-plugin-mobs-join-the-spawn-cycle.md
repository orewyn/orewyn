# ADR-0418. Plugin mobs join the spawn cycle through rules in the manifest

## Context

A plugin's mob must spawn, count towards the caps and despawn as vanilla mobs do. The spawn cycle is native and runs on the tick thread ([ADR-0275](ADR-0275-the-spawn-cycle.md)), so it cannot ask a plugin about each attempt.

## Decision

- A manifest declares rules under `[plugin.spawns.<type>]`: a category, biomes, a range of light, weight and group size. The type is the vanilla type that the mob looks like, which gives its body, placement and the blocks it may stand on. It needs `host:entities/write`. The number of rules and what else they may name are in [ADR-0559](ADR-0559-one-plugin-runs-every-mob.md).
- The cycle adds each rule to the spawn lists of its biomes, in the worlds that the plugin sees. A plugin mob counts towards the caps of its category and despawns by it: every category but `creature` despawns far from players.
- The light range replaces vanilla's light, block and taste rules of the type. It is read with the sky dimmed by the time of day.
- The mob is an entity of the plugin, with a number from 2^31 up. The plugin learns of it through `orewyn:world/entity-spawned` and of its end through `orewyn:world/entity-removed`. It counts towards the plugin's limit of entities.
- Rules are static. Registering them at runtime would be state to restore after a reload and a replay.

## Consequences

- A biome or type that the data does not know spawns nothing and says nothing.

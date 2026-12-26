# i0728. Plugin mobs join the spawn cycle through rules in the manifest

Status: accepted. One rule for each type, at most 16, and what a rule may ask are replaced by [ADR i1530](i1530-one-plugin-runs-every-mob.md).

## Context

[Issue 728](https://github.com/orewyn/orewyn/issues/728) asks that a plugin's mob spawns, counts towards the caps and despawns as vanilla mobs do. The cycle is native and runs on the tick thread ([ADR i0207](i0207-the-spawn-cycle.md)), so it cannot ask a plugin about each attempt.

## Decision

- A manifest declares `[plugin.spawns.<type>]`: a category, biomes, and a range of light, weight and group size. The type is the vanilla type that the mob looks like, which gives its body, its placement and the blocks it may stand on. It needs `host:entities/write`.
- The cycle adds each rule to the spawn lists of its biomes, in the worlds that the plugin sees. A plugin mob counts towards the caps of its category and despawns by it: every category but `creature` despawns far from players.
- The light range replaces vanilla's light, block and taste rules of the type. It is read with the sky dimmed by the time of day.
- The mob is an entity of the plugin, with a number from 2^31 up. The plugin learns of it through `orewyn:world/entity-spawned` and of its end through `orewyn:world/entity-removed`. It counts towards the plugin's limit of entities.
- Rules are static. A runtime call that registers them would be state to restore after a reload and a replay.

## Consequences

- No new host call and no WIT change.
- A plugin has one rule for each vanilla type, because the type is all that tells its mobs apart. A rule name in the entity event is the upgrade when a plugin needs two.
- A rule cannot ask a question of its own code, such as a block below or a height. Those can be added as keys.
- A biome or a type that the data does not know spawns nothing and says nothing.

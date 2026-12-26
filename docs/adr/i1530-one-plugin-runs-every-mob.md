# i1530. One plugin runs every mob of a survival world

Status: accepted

## Context

[Issue 1530](https://github.com/orewyn/orewyn/issues/1530) asks that a plugin runs all mobs of a busy world. A plugin had at most 1,024 entities ([ADR i0194](i0194-plugin-entities.md)), read them one call each ([ADR i0208](i0208-plugin-mobs-steer-through-one-batched-call.md)) and had one spawn rule for each vanilla type, at most 16, with biomes and light only ([ADR i0728](i0728-plugin-mobs-join-the-spawn-cycle.md)).

## Decision

- The limit is the config key `plugin-limits.entities`, 1 to 1,000,000, 1,024 by default. It holds for each plugin over all worlds, the mobs of its spawn rules included, and bounds the mobs of one `drive`. The kernel counts each plugin's entities instead of scanning them.
- `host:entities/read.entities` answers every entity of the plugin in one world in one call: number, type, place, velocity, on ground, health and components. It is one world, as `drive` is, because a number names an entity of a world. Health is what hits left of it, else that of its type among the native mobs, and none for a type that has none there. Plugin mobs cannot be hurt yet; [issue 1531](https://github.com/orewyn/orewyn/issues/1531) is where that changes.
- A manifest has `[plugin.spawns.<type>]` or `[[plugin.spawns.<type>]]`, at most 256 rules in all. A rule names `biomes`, `structures` or both, and may name `blocks` (the block below the feet, or `#` tags), `height`, `sky-light` and `block-light` beside `light`.
- A rule that names a structure joins the structure's list of its category, which replaces the biome's and its rules. Where the structure has no list of its own for the category, the rule joins the biome's list within the structure's pieces.
- `extract-data` also reports the living types of the `misc` category, such as villagers and golems. Vanilla's cycle still spawns none of them; only a rule of a plugin does.
- The rules stay data that the native cycle reads, and the cycle stays in the core. It does not ask a plugin about an attempt.

## Consequences

- Measured with `world:pen` and `world:pen-plugin` (the same cows, read and driven by one plugin each tick, no senses or paths), one run each at 200 and 800 cows: 9.4 µs of median tick a cow against 7.8 µs native, and 6.8 KiB of memory against 6.3 KiB.

- A rule with `biomes = ["minecraft:the_void"]` no longer keeps a plugin to the mobs of structure templates for a type such as the villager, as such a type can now spawn by itself. A height below the world does.
- The mobs of two rules for one type look alike in `entity-spawned`. A plugin tells them apart by their place; a rule name in the event is the upgrade.
- A read of many mobs is as large as their components, and each tick the kernel still copies every plugin entity for it ([ADR i0194](i0194-plugin-entities.md) names the upgrade). The plugin's call has its deadline: a plugin that works through thousands of mobs spreads the work over ticks.
- The security questions are in the [review record](../design/security.md#review-record).

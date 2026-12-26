# ADR-0559. One plugin runs every mob of a survival world

## Context

A survival world has many more mobs, of more kinds, than a plugin's entities and spawn rules covered when each was read by a call of its own.

## Decision

- `plugin-limits.entities`, 1 to 1,000,000, 1,024 by default, limits the entities of each plugin over all worlds, the mobs of its spawn rules included, and bounds the mobs of one `drive`.
- `host:entities/read.entities` answers every entity of the plugin in one world in one call: number, type, place, velocity, on ground, health and components. It is one world, as for `drive`, because a number names an entity of a world. Health is what hits left of it, else that of its type among the native mobs, and none for a type that has none there.
- A manifest has `[plugin.spawns.<type>]` or `[[plugin.spawns.<type>]]`, at most 256 rules in all. A rule names `biomes`, `structures` or both, and may name `blocks` (the block below the feet, or `#` tags), `height`, `sky-light` and `block-light` beside `light`.
- A rule that names a structure joins the structure's list of its category, which replaces the biome's and its rules. Where the structure has no list of its own for the category, the rule joins the biome's list within the structure's pieces.
- `extract-data` also reports the living types of the `misc` category, such as villagers and golems. Vanilla's cycle spawns none of them; only a rule of a plugin does.
- The rules are data that the native cycle reads, and the cycle stays in the core. It does not ask a plugin about an attempt.

## Consequences

- A rule with `biomes = ["minecraft:the_void"]` does not keep a plugin to the mobs of structure templates, as the type can spawn by itself. A height below the world does.
- The mobs of two rules for one type look alike in `entity-spawned`. A plugin tells them apart by their place.
- The kernel copies every plugin entity for a read each tick ([ADR-0265](ADR-0265-plugin-entities.md)). The plugin's call has its deadline, so a plugin that works through thousands of mobs spreads the work over ticks.

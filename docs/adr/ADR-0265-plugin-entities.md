# ADR-0265. Plugins name their entities by number

## Context

A call of a plugin applies after the calls of the tick, so a spawn cannot answer with an ID or a handle of the new entity.

## Decision

- A plugin names its entities by a number of its own for each world, through the host contracts `host:entities/read` and `host:entities/write`. No plugin reaches another plugin's entity or one of the host, and there is no entity handle.
- An entity of a plugin is a store entity in the kernel's entity table, so entity tracking shows it and queries for its components include it.
- A plugin attaches only components that its own manifest defines, with exactly their size.
- A read sees what the last tick left, published by the kernel after the changes of a tick, so it does not depend on which thread ran first and a replay repeats it.
- `orewyn:world/entity-spawned` and `entity-removed` are world events for every entity that is no player, NPC or falling block, also dropped items, experience orbs and the entities of a world that unloads. They carry the type, the position and, for a plugin's entity, the plugin and its number.
- Entities leave the world when removed, when their world unloads and when their plugin is disabled or removed. A hot reload and a single trap keep them. What is saved is in [ADR-0448](ADR-0448-entities-are-saved-with-their-chunk.md).
- The type must be a vanilla one other than `player`, positions are finite and within 30,000,000, and a component row has its declared size. The number of entities of a plugin is limited ([ADR-0559](ADR-0559-one-plugin-runs-every-mob.md)). The default grants neither permission.

## Consequences

The published copy of all plugin entities is built again each tick.

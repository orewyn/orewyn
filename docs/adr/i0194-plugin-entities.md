# i0194. Plugins name their entities by number

Status: accepted. The fixed limit of 1024 entities is replaced by [ADR i1530](i1530-one-plugin-runs-every-mob.md).

## Context

The entities milestone asks that a plugin spawns, reads, moves and removes entities, attaches components to them and hears spawn and remove events. A call of a plugin applies after the calls of the tick, so a spawn cannot answer with an ID or a handle of the new entity. A handle also has no region of its own for anything but players.

## Decision

- A plugin names its entities by a number of its own for each world, as it names its NPCs ([ADR 0485](0485-player-npcs.md)). Two host contracts, `host:entities/read` and `host:entities/write`. No plugin reaches another plugin's entity or one of the host, and there is no entity handle.
- An entity of a plugin is a store entity in the kernel's entity table, so entity tracking shows it and queries for its components include it. World and region copies see it in their queries by its world and by the region of its position.
- A plugin attaches only components that its own manifest defines, with exactly their size.
- A read sees what the last tick left, published by the kernel after the changes of a tick, so it does not depend on which thread ran first and a replay repeats it.
- `orewyn:world/entity-spawned` and `entity-removed` are world events for every entity that is no player, NPC or falling block, also dropped items, experience orbs and the entities of a world that unloads. They carry the type, the position and, for a plugin's entity, the plugin and its number. A region copy gets those in its region.
- Entities go when removed, when their world unloads and when their plugin is disabled or removed. A hot reload and a single trap keep them.

## Consequences

The security questions ([standards](../design/security.md)): the new inputs are host imports, behind two permissions. The type must be a vanilla one other than `player`, positions are finite and within 30,000,000, a component row has its declared size, and a plugin has at most 1024 entities, which bounds the queue, the published copy and the events. There is no new listener, file reader or config key, and the default grants nothing.

Not yet: entity metadata (display entities and holograms), velocity and passengers for plugins, clicks, and saving, which [ADR i1036](i1036-entities-are-saved-with-their-chunk.md) added. A region copy may name a position outside its region, as it may for blocks. The published copy of all plugin entities is built again each tick; publishing only what changed is the upgrade path.

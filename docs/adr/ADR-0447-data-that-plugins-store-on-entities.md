# ADR-0447. Data that plugins store on entities is saved with the entity

## Context

Plugins need values that last as long as their entity, also after a restart, and `host:entities` reaches only the caller's own entities. A plugin component has one owner, a fixed size and a version, and no other plugin reads it by key.

## Decision

- A plugin's entity is named by the ID of the plugin that spawned it, its world and that plugin's number. In `host:data` an empty ID is the calling plugin. The SDK refuses an empty ID that a plugin passes on, because events give one for an entity of no plugin.
- The values are part of the entity in the kernel store and are saved as `orewyn.owner.values` of the entity file. Vanilla ignores the `orewyn` compound. An entity that is kept and not run, because its plugin is off, keeps them.
- A write applies at the end of the tick, after a spawn asked for in the same call. A read sees the last tick.
- Keys, sharing, permissions and tick limits are those of [ADR-0424](ADR-0424-data-that-plugins-store.md). An entity holds at most 32 KiB. The default grants nothing.
- Entities that no plugin spawned are named by UUID ([ADR-0471](ADR-0471-entities-are-named-by-uuid-for-stored-data.md)).

## Consequences

- A change of the values alone does not mark a chunk as changed; a chunk with entities is written at each save.

# i1034. Data that plugins store on entities is saved with the entity

Status: accepted

## Context

Issue [#1034](https://github.com/orewyn/orewyn/issues/1034) is the part of [#525](https://github.com/orewyn/orewyn/issues/525) about entities of plugins: typed values that last as long as the entity, also after a restart. Entities are saved with their chunk since [ADR i1036](i1036-entities-are-saved-with-their-chunk.md). The keys, values, sharing and limits are those of [ADR i0800](i0800-data-that-plugins-store.md). `host:entities` reaches only the caller's own entities, so another plugin needs a way to name one.

## Decision

- An entity is named by the ID of the plugin that spawned it, its world and that plugin's number, which is how entity events and hits name it. In `host:data` an empty ID is the calling plugin. The SDK refuses an empty ID that a plugin passes on, because events give one for an entity of no plugin.
- The values are part of the entity in the kernel store, and are saved as `orewyn.owner.values` of the entity file. Vanilla ignores the `orewyn` compound. An entity that is kept and not run, because its plugin is off, keeps them.
- A write applies at the end of the tick, after a spawn asked for in the same call. A read sees the last tick.
- Rejected: a UUID as the name. A plugin does not learn the UUID of an entity that it spawns, and entity events do not carry one.
- Rejected: a plugin component for the values. A component has one owner, a fixed size and a version, and no other plugin reads it by key.

## Consequences

The security questions ([standards](../design/security.md)): the new inputs are one function of `host:data/read` and one of `write`, behind the same permissions, and one byte array of the entity file, which the world folder's size limits bound. A write is checked as for chunks and counts against the same limits of a plugin's tick; an entity holds at most 32 KiB, and a plugin has at most 1024 entities. There is no new listener, file reader or config key, and the default grants nothing.

Entities that no plugin spawned (mobs of the spawn cycle or a command, dropped items, placed entities) hold no values yet, because plugins have no name for them; [ADR i1140](i1140-entities-are-named-by-uuid-for-stored-data.md) later named them by UUID. A change of the values alone does not mark a chunk as changed; a chunk with entities is written at each save.

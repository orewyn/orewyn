# i1140. Entities that no plugin spawned are named by their UUIDs

Status: accepted

## Context

Issue [#1140](https://github.com/orewyn/orewyn/issues/1140) is the part of [#525](https://github.com/orewyn/orewyn/issues/525) that [ADR i1034](i1034-data-that-plugins-store-on-entities.md) left: values on mobs of the spawn cycle or a command, dropped items and placed entities. `host:entities` numbers only the entities that a plugin spawned. Rays and sensors already answer the UUID of each entity, and every store and placed entity has one that is saved with it.

## Decision

- `host:data` has `any-entity` and `set-any-entity`, which name an entity by its world and UUID. In the SDK the calls of `entity_data` take `EntityName::Uuid`. The names by plugin and number stay.
- The entity events (`entity-spawned`, `entity-removed`, `attack`, `interact-entity`) carry the UUID, in the SDK as `uuid: u128`.
- The values of a store entity are saved in its `orewyn` compound. Those of an armour stand, item frame or painting are the byte array `orewyn:data` of its own compound, because the `orewyn` compound marks the entities that the kernel runs. Vanilla ignores both.
- Sharing, limits and the time of a write are those of ADR i1034. An entity can be named in the tick that it appears in, so a handler of `entity-spawned` can write on it.
- The kernel publishes the values by UUID only while a loaded plugin imports the two calls.
- Item entities whose values differ do not merge.
- Rejected: a number that the host gives to each entity. A second name beside the UUID that would have to be saved and that rays and sensors do not answer.

## Consequences

The security questions ([standards](../design/security.md)): the new inputs are one function of `host:data/read` and one of `write`, behind the same permissions, a UUID string that is parsed, and one byte array of an entity compound, which the world folder's size limits bound. A write is checked as for plugin entities and counts against the same limits of a plugin's tick; an entity holds at most 32 KiB. A plugin with `host:data/write` can put values on every entity, so the entity files grow with the number of entities, as the chunk files do with blocks. There is no new listener, file reader or config key, and the default grants nothing.

The type of `TargetEntity` and `EventEntity` changed, so plugins are rebuilt.

Known limits:

- Values go with their entity: a mob that despawns or dies, an item that is picked up, a stand or frame that is broken.
- Players have their own calls. NPCs, minecarts, falling blocks and primed TNT hold none, and nor does an entity that is kept in its chunk and not run.
- `ponytail:` the publication copies every entity each tick while a plugin imports the calls. Upgrade path: keep the map as entities and chunks come and go.

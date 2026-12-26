# ADR-0471. Entities that no plugin spawned are named by their UUIDs

## Context

Plugins must store values ([ADR-0447](ADR-0447-data-that-plugins-store-on-entities.md)) on mobs, dropped items and placed entities that they did not spawn and so cannot name by number. A second host-given number is rejected: rays and sensors answer UUIDs, which are saved.

## Decision

- `host:data` has `any-entity` and `set-any-entity`, which name an entity by world and UUID. In the SDK the calls of `entity_data` take `EntityName::Uuid`. Naming by plugin and number stays.
- The entity events (`entity-spawned`, `entity-removed`, `attack`, `interact-entity`) carry the UUID, in the SDK as `uuid: u128`. An entity can be named in the tick that it appears in.
- The values of a store entity are saved in its `orewyn` compound. Those of an armour stand, item frame or painting are the byte array `orewyn:data` of its own compound, because the `orewyn` compound marks the entities that the kernel runs. Vanilla ignores both.
- Sharing, limits and the time of a write are those of ADR-0447: a write counts against a plugin's tick limits, and an entity holds at most 32 KiB.
- The permissions are `host:data/read` and `host:data/write`; the default grants nothing.
- The kernel publishes values by UUID only while a loaded plugin imports the two calls.
- Item entities whose values differ do not merge.

## Consequences

- A plugin with `host:data/write` can put values on every entity, so entity files grow with the number of entities.
- Values go with their entity when it despawns, dies, is picked up or is broken.
- NPCs, minecarts, boats, falling blocks, primed TNT and entities that are kept in their chunk and not run hold none. Players have their own calls.

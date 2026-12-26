# i0190. Placed entities live in their chunk

Status: accepted

## Context

Players place armour stands, item frames, glow item frames and paintings ([issue 190](https://github.com/orewyn/orewyn/issues/190)). Clients must see them, and they must be saved in the Anvil entity files ([ADR 0221](0221-entity-and-poi-files-and-the-coverage-table.md)). They stay where they are put, so they have the life of the chunk that they are in, much as block entities do.

## Decision

These four types are chunk data, like block entities, not entities of the store.

- `Chunk::placed` holds them: typed fields, plus the original NBT, which is written back verbatim.
- They load and unload with their chunk, are saved when the chunk is saved, and are copied with the chunk.
- Tracking gives each a client-visible ID while its chunk is loaded.
- Placement follows vanilla: the faces, the support, the overlap, and a painting variant picked at random among the largest placeable ones that fit. The facts of the variants come from `data/vanilla`.

Rejected: entities of the kernel store (`State::entities`) with their own path to load and save them. It would duplicate what the chunk already does to load, save, unload and copy.

Leash knots are not part of this: they come with leashing ([ADR i0625](i0625-leash-knots-come-with-leashing.md)).

## Consequences

No second load, save or copy path, and a saved entity keeps what orewyn does not type. An entity of this kind that has to move or act needs more than the chunk gives it.

Known limits, each a shortcut:

- Support is judged by whole cubes, not by collision shapes.
- An armour stand does not fall, and does not rest on slabs.
- A hanging entity is not popped off when its support goes. None can be hit, broken or changed yet ([combat milestone](../milestones/combat.md)).
- The `entity_data` and `custom_name` components of the item are not applied.
- Plugins do not see these entities. [ADR i1140](i1140-entities-are-named-by-uuid-for-stored-data.md) later let them store values on one, named by its UUID.

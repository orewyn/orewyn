# ADR-0262. Placed entities live in their chunk

## Context

Armour stands, item frames, glow item frames and paintings stay where they are put, so they have the life of their chunk, much as block entities do.

## Decision

- These four types are chunk data, not entities of the store, which would duplicate what the chunk does to load, save, unload and copy. Leash knots are not part of this ([ADR-0394](ADR-0394-leash-knots-come-with-leashing.md)).
- `Chunk::placed` holds them: typed fields, plus the original NBT, which is written back verbatim. They are saved in the Anvil entity files.
- Tracking gives each a client-visible ID while its chunk is loaded.
- Placement follows vanilla: the faces, the support, the overlap, and a painting variant picked at random among the largest placeable ones that fit. The facts of the variants come from `data/vanilla`.

## Consequences

A saved entity keeps what orewyn does not type. An entity of this kind that has to move or act needs more than the chunk gives it.

Known limits:

- Support is judged by whole cubes, not by collision shapes.
- An armour stand does not fall, does not rest on slabs and cannot be broken.
- A hanging entity is not popped off when its support goes.
- The `entity_data` and `custom_name` components of the item are not applied.

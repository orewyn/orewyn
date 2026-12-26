# i1279. End crystals are placed entities that explode

Status: accepted

## Context

An end crystal stands where it was put and never moves, and any hit sets it off. It must be saved, shown to clients and generated on the spikes of the End ([issue #1279](https://github.com/orewyn/orewyn/issues/1279)). The dragon fight (End mobs milestone) will heal from crystals and place them again.

## Decision

A crystal is a placed entity in `Chunk::placed` ([ADR i0190](i0190-placed-entities-live-in-their-chunk.md)), not an entity of the store: it needs no tick. It is the first of them that can be hit: melee and every projectile find it through the number that tracking gave it, remove it and queue a blast in the one explosion service ([ADR i0202](i0202-explosions.md)). A blast removes the crystals that it reaches and queues nothing, as vanilla does.

## Consequences

- Loading, saving, copies, schematics and tracking come with the placed entities.
- The dragon fight finds crystals in chunk data and sets their beam target there. A change to a beam has to reach clients, which tracking does not do for placed entities yet.
- Plugins do not list or spawn crystals, as with the other placed entities.

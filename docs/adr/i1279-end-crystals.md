# i1279. End crystals are placed entities that explode

## Context

An end crystal never moves and needs no tick, and any hit sets it off.

## Decision

A crystal is a placed entity in `Chunk::placed` ([ADR i0190](i0190-placed-entities-live-in-their-chunk.md)), not an entity of the store. Melee and every projectile find it through the number that tracking gave it, remove it and queue a blast in the explosion service ([ADR i0202](i0202-explosions.md)). A blast removes the crystals that it reaches and queues nothing, as vanilla does.

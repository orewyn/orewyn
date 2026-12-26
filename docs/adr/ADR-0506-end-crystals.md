# ADR-0506. End crystals are placed entities that explode

## Context

An end crystal never moves and needs no tick, and any hit sets it off.

## Decision

A crystal is a placed entity in `Chunk::placed` ([ADR-0262](ADR-0262-placed-entities-live-in-their-chunk.md)), not an entity of the store. Melee and every projectile find it through the number that tracking gave it, remove it and queue a blast in the explosion service ([ADR-0271](ADR-0271-explosions.md)). A blast removes the crystals that it reaches and queues nothing, as vanilla does.

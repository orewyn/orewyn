# ADR-3628. Armour stands move by the physics of living entities

## Context

[ADR-2868](ADR-2868-armour-stands-break-and-fall.md) gave stands gravity only, so that water and pistons passed through them. In vanilla an armour stand is a living entity that nothing steers and that other entities cannot push.

## Decision

Stands stay chunk data. Each tick the kernel runs the living physics of `orewyn:physics/api` on each, with no input, and keeps its velocity beside the chunk, unsaved. Moving blocks meet stands as they meet mobs. A stand and an empty minecart that are as near as in vanilla part.

## Consequences

Every stand near a player runs the physics each tick, which costs more than the fall test did. A stand that is moving when its chunk unloads starts again from rest. A stand does not move into a chunk that is not loaded. Boats, falling blocks and carts are still not moved by pistons.

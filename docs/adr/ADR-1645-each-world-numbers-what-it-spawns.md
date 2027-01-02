# ADR-1645. Each world numbers what it spawns

## Context

Worlds are to run the steps of a tick at the same time ([#1637](https://github.com/orewyn/orewyn/issues/1637)). A counter that all worlds share makes the UUID and the draws of what one world spawns depend on what another spawned first. This amends the limit of [ADR-0271](ADR-0271-explosions.md).

## Decision

Each world counts its own drops, projectiles, lightning strikes and copies of the entities of structures. Each UUID made from such a count, and that of a copy, includes the world. Explosions wait in a queue for each world, and at most 128 of one world run in one tick. A count stays when its world unloads, so that a world of the same ID does not number the same again.

## Consequences

Two worlds that spawn the nth thing of a sort in the same tick draw the same random numbers, and their UUIDs still differ. With one world, draws are as before. A copy of a structure's entity gets another UUID than before, because its UUID did not include the world. A tick can now run 128 explosions in each world, so its cost grows with the number of worlds, which the config bounds. Nothing that is saved is read differently.

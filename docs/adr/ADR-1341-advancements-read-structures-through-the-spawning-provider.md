# ADR-1341. Advancements read structures through the spawning provider

## Context

A location condition can name a structure, and only the spawning provider reads the structure data of a chunk ([ADR-0285](ADR-0285-the-kernel-reports-deeds.md), [ADR-0705](ADR-0705-structure-starts-load-for-the-spawn-cycle.md)).

## Decision

Once a second the kernel reads the structures of the chunk of each player with advancements, through the spawning provider of the world, and loads the start chunks as the spawn cycle does. A position is in a structure when a piece of it holds the position.

## Consequences

A world without a spawning provider has no structures for its advancements. The start chunks of every structure that reaches a player load, also of those that have no mobs of their own.

# ADR-0680. Mobs and players crowd in one step of the tick

## Context

Vanilla pushes and crams from the tick of each living entity, so each pair is met twice and in the order in which entities tick. Here mobs move at once on the workers ([ADR-0552](ADR-0552-mobs-compute-on-the-workers.md)).

## Decision

- Pushing and cramming are one step after the mobs have moved. It reads the boxes of all, then applies what each gains. The speed moves the mob in the next tick.
- The step is core: a client works out its own pushing, so the instance must agree ([core](../design/core.md)).
- A lookup by cells of 2 blocks, built each tick, finds what overlaps, so the cost grows with the bodies and those that each touches.
- The instance never moves a player for a push.

## Consequences

- A push sees where all stood after the tick, not between two of them.
- Many bodies in one spot still cost their square, as in vanilla. Cramming thins them out.

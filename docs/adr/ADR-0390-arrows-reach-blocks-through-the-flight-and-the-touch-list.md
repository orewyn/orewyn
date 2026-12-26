# ADR-0390. Arrows reach blocks through the flight and the touch list

## Context

A target needs the point where a projectile hit it, and a wooden button or a plate must know that an arrow is in it.

## Decision

- A flight that meets a block reports the block and the point (`Struck`). The kernel passes it to the live block through `LiveBlocks::projectile_hit`, which does nothing by default.
- Arrows and tridents are in the list of entities that touch blocks ([ADR-0280](ADR-0280-the-kernel-notes-which-entities-touch-a-block.md)), where their box is at the end of the tick. Plates, tripwires and buttons need nothing of their own.

## Consequences

- A block that reacts to a hit implements the same hook.
- An arrow that crosses a tripwire inside one tick does not trip it; vanilla checks its whole way.

# i0599. Arrows reach blocks through the flight and the touch list

Status: accepted

## Context

Projectiles fly in the kernel ([ADR i0642](i0642-projectiles-fly-in-the-kernel.md)) and redstone is a live block provider. A target needs the point where a projectile hit it, and a wooden button and a plate need to know that an arrow is in them.

## Decision

- A flight that meets a block reports the block and the point (`Struck`). The kernel passes it to the live block through `LiveBlocks::projectile_hit`, which does nothing by default.
- Arrows and tridents are in the list of entities that touch blocks ([ADR i0235](i0235-the-kernel-notes-which-entities-touch-a-block.md)), where their box is at the end of the tick. Plates, tripwires and buttons then need nothing of their own.
- The arrow cases in `tests/vanilla/arrows` are recorded like circuit cases. Only the kernel runs them: the in-memory host of the engine has no physics.

## Consequences

A later block that reacts to a hit (bell, campfire, TNT) implements the same hook. An arrow that crosses a tripwire inside one tick does not trip it; vanilla checks its whole way.

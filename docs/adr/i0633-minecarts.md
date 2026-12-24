# i0633. Minecarts live with their chunks in the kernel

Status: accepted

## Context

A cart moves every tick, presses detector rails, must be saved in its chunk, and its rides must
match vanilla tick for tick. The entity framework holds items and plugin entities, which are not
saved and have no vehicle physics.

## Decision

- Carts are a store of each world in the kernel, as falling blocks are
  ([ADR 0630](0630-falling-blocks.md)): opened and saved with their chunk, under the entity list.
- The physics is vanilla's `OldMinecartBehavior`, with its order of floating-point operations.
  The experimental minecart behaviour is not built.
- Rides are recorded from vanilla by the circuit recorder and replayed with no hand-written
  expected values.

## Consequences

Saving and the replay harness come with the store. Plugins do not see carts, and a cart cannot
enter a chunk that is not loaded in full. Riding and the other cart kinds add to the same store.

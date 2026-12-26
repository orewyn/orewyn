# ADR-0395. Minecarts live with their chunks in the kernel

## Context

A cart moves every tick, presses detector rails, must be saved in its chunk, and its rides must match vanilla tick for tick. The plugin entities have no vehicle physics.

## Decision

- Carts are a store of each world in the kernel, as falling blocks are ([ADR-0229](ADR-0229-falling-blocks.md)): opened and saved with their chunk, under the entity list.
- The physics is vanilla's `OldMinecartBehavior`, with its order of floating-point operations. The experimental minecart behaviour is not built.
- Rides are recorded from vanilla and replayed with no hand-written expected values.

## Consequences

- A cart cannot enter a chunk that is not loaded in full.

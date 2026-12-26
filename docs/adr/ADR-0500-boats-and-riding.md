# ADR-0500. Boats are chunk-held vehicles, and riding names no vehicle

## Context

Boats, minecarts and mounts all need riding. Minecarts live with their chunks, not in the kernel's entity store, which has no vehicle sizes or client-moved entities.

## Decision

- A boat lives with its chunk, as a minecart does. `kernel::vehicle` holds what the two share: the collection by chunk, the wobble of a hit and the container.
- `kernel::riding` keeps seats by entity ID and knows no vehicle kind. Each vehicle tells it where it is and moves its riders.
- The steering rider's client moves the boat, as in vanilla. The kernel checks the distance and the blocks and sends the boat back when a move fails.

## Consequences

Boats are not in the entity store, so pushing and damage other than a player's blow do not reach them.

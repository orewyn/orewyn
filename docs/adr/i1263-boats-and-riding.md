# i1263. Boats are chunk-held vehicles, and riding names no vehicle

Status: accepted

## Context

Players need boats, and minecarts, horses and striders will need riding after them ([riding and boats](../design/riding.md)). Minecarts already live with their chunks rather than in the kernel's entity store, which holds mobs and items and has no vehicle sizes or client-moved entities.

## Decision

- A boat lives with its chunk, as a minecart does. `kernel::vehicle` holds what the two share: the collection by chunk, the wobble of a hit and the container.
- `kernel::riding` keeps seats by entity ID and knows no vehicle kind. Each vehicle tells it where it is and moves its riders.
- The steering rider's client moves the boat, as vanilla does. The kernel checks the distance and the blocks, and sends the boat back when a move fails.

## Consequences

Minecarts and mounts get riding without a change to it. Boats are no entities of the entity store, so plugins, pushing, mobs in boats and damage other than a player's blow do not reach them until vehicles move into that store.

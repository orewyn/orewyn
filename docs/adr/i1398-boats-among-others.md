# i1398. Mobs ride boats through the seats of every vehicle, and boats raise the entity events

Status: accepted

## Context

[ADR i1263](i1263-boats-and-riding.md) keeps boats with their chunks, outside the entity store, so mobs, leashes, hoppers and plugins did not reach them ([riding and boats](../design/riding.md)). Moving vehicles into the store is a large change that also affects minecarts.

## Decision

- Boats stay chunk vehicles. Each system that should reach them looks at them beside the entities.
- A mob in a boat holds the boat's ID as its vehicle, as one in an entity does, so that no other system moves it, and takes a seat in `kernel::riding`. It is saved as a mob that rides nothing.
- A plugin learns of boats from `entity-spawned` and `entity-removed`, raised by comparing the boats of one tracking pass with those of the last, so that every way of appearing and going is covered. No contract changes.

## Consequences

No migration and no new contract. A plugin cannot list, change or keep values on a boat until vehicles move into the entity store.

# ADR-0521. Mobs ride boats through the seats of every vehicle, and boats raise the entity events

## Context

Boats are chunk vehicles outside the entity store ([ADR-0500](ADR-0500-boats-and-riding.md)), and moving vehicles into the store is a large change that also affects minecarts.

## Decision

- Boats stay chunk vehicles. Each system that should reach them looks at them beside the entities.
- A mob in a boat holds the boat's ID as its vehicle, as one in an entity does, so no other system moves it, and takes a seat in `kernel::riding`. It is saved as a mob that rides nothing.
- Plugins learn of boats from `entity-spawned` and `entity-removed`, raised by comparing the boats of one tracking pass with those of the last.

## Consequences

A plugin cannot change or keep values on a boat.

# ADR-0398. Projectiles fly in the kernel, by one engine

## Context

A thrown thing does not move as a colliding body does: vanilla takes a line from where it is to where it would be and ends the flight at the first block or entity on it. Every kind, and mobs too, needs the same flight.

## Decision

- The kernel flies projectiles (`orewyn::kernel::projectiles`), after blocks and loose items in the tick. Each is an entity with a part for its flight, so tracking shows it and plugins see it spawn and go.
- `Flight` is the one engine: gravity, drag, the way, the hit. It asks physics for the first block shape on a line (`Physics::clip`) and whether water reaches into a box (`Physics::wet`).
- A hit on a player goes through `orewyn:player/damage`, and a plugin cancels it there.
- A throw is a use of an item, so a plugin cancels it with `orewyn:player/use-item`.
- A new kind adds its numbers and its hit, not a second flight.

## Consequences

- Water currents do not push projectiles, and portals do not take them.
- A mob without health only takes an arrow that hits it.

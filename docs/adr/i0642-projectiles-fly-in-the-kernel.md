# i0642. Projectiles fly in the kernel, by one engine

Status: accepted

## Context

[Milestone 0.3.1](../milestones/0.3.1.md) asks for one projectile engine with a small definition for each kind, which mobs of later milestones use too ([issue 642](https://github.com/orewyn/orewyn/issues/642)). The prompt names `vanilla:physics` for the movement. A thrown thing does not move as a body that collides does: vanilla takes a line from where it is to where it would be and ends the flight at the first block or entity on it.

## Decision

- The kernel flies projectiles (`orewyn::kernel::projectiles`), after blocks and loose items in the tick. Each is an entity with a part for its flight, so tracking shows it and plugins see it spawn and go.
- `Flight` is the one engine: gravity, drag, the way, the hit. It asks physics for two new things, the first block shape on a line (`Physics::clip`) and whether water reaches into a box (`Physics::wet`).
- A hit on a player goes through `orewyn:player/damage`, as every damage does. A plugin cancels it there.
- A throw is a use of an item, so a plugin cancels it with `orewyn:player/use-item`.
- Proof: `cargo xtask projectile-record` throws the cases of `tests/vanilla/projectiles` in the vanilla server, and `Flight` matches each tick to the last digit.

## Consequences

- Arrows, tridents and the rest add their numbers and their hit, not a second flight.
- `ponytail:` projectiles are not saved, water currents do not push them, portals do not take them, only players are hurt by them, bows and crossbows take only plain arrows, they and tridents ignore enchantments, and a thrown ender pearl keeps no chunks loaded ([#640](https://github.com/orewyn/orewyn/issues/640)).

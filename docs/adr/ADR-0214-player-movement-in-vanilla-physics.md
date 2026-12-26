# ADR-0214. `vanilla:physics` moves a player tick by tick

## Context

Vanilla's client computes fluids, climbing, elytra and flight, and its server only checks distance and collision ([ADR-0149](ADR-0149-collision-shapes-and-vanilla-physics.md)). A check can bound these movements or compute them.

## Decision

- `Physics::tick` moves a `Mover` by one tick under the keys that are held. It is the client's `aiStep` with `Player.tick` around it, in the arithmetic of Java: its sine table, its `float` factors and its order. A `Mover` has a size for each pose, so a box of any size moves by the same rules.
- What a block does comes from vanilla where it is a number (friction, speed, jump and bounce, in `reports/collision.json`) and from the block's name where it is a rule.
- The proof is the courses of `cargo xtask movement-record`: each tick ends at vanilla's position, to the last bit, and on its ground, wall, sprint and glide state. A new rule comes with a course.
- The instance's check of a move does not simulate ([ADR-0150](ADR-0150-movement-validation-behind-the-movement-event.md)). Scaffolding holds up a box that stands on it and lets one in from the side.

## Consequences

- The client class for the own player is not in the server jar, so `MovementOracle` and `Physics::tick` hold its key handling and creative flight by hand. A session with a real client checks them.
- Not modelled: attributes of items (depth strider, soul speed), boats and other entities, and the blocks in the middle of a move of more than a block a tick.
- A plugin that checks moves may keep its own bounds, and can use the tick where they are loose.

# 0540. vanilla:physics moves a player tick by tick

Status: accepted

## Context

[ADR 0198](0198-collision-shapes-and-vanilla-physics.md) left `vanilla:physics` with collision and step-up. [Milestone 0.2.0](../milestones/0.2.0.md) asks for fluids, climbing, the blocks that change movement, elytra and creative flight. Vanilla's client computes these; its server only checks distance and collision. A check can bound them, as the anti-cheat does ([ADR 0460](https://github.com/orewyn/assay/blob/main/docs/adr/0460-predictive-movement-checks.md)), or compute them.

## Decision

- `Physics::tick` moves a `Mover` by one tick under the keys that are held. It is the client's `aiStep` with `Player.tick` around it, in the arithmetic of Java: its sine table, its `float` factors and its order. A `Mover` has a size for each pose, so a box of any size moves by the same rules.
- What a block does comes from vanilla where it is a number (friction, speed, jump and bounce, in `reports/collision.json`) and from the block's name where it is a rule.
- The proof is the recorded courses of `cargo xtask movement-record`: each tick of each has to end at vanilla's position, to the last bit, and on its ground, wall, sprint and glide state. A new rule comes with a course.
- The instance's check of a move stays as [ADR 0199](0199-movement-validation-behind-the-movement-event.md) has it: it does not simulate. It learns one thing: scaffolding holds up a box that stands on it and lets one in from the side.

## Consequences

- Items, mobs and knocked players can move with the game's rules without a second implementation.
- The client class for the own player is not in the server jar, so `MovementOracle` and `Physics::tick` hold its key handling and creative flight by hand. A session with a real client is what checks them.
- Not modelled: status effects (added by [ADR i0199](i0199-status-effects-are-synced-by-difference.md)), attributes of items (depth strider, soul speed), boats and other entities, and the blocks in the middle of a move of more than a block a tick.
- The anti-cheat keeps its own bounds. It could use the tick where its bounds are loose.
- Who checks out an older `data/vanilla` has to run `cargo xtask extract-data` again: the collision report gained `factors`.

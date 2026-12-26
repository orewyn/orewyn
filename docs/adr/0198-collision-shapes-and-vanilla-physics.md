# 0198. Physics is an engine contract over collision shapes taken from vanilla

Status: accepted

## Context

The [movement milestone](../milestones/movement.md) needs the collision shape of every block state, and physics that later moves falling blocks, items, mobs and minecarts too. Writing the shapes by hand would drift from the game, and Mojang data is never committed ([ADR 0012](0012-vanilla-data-not-committed.md)).

## Decision

- `cargo xtask extract-data` runs `crates/orewyn/java/CollisionReport.java` against the vanilla server and writes `reports/collision.json`: the distinct shapes, each a list of boxes, and one shape index for each block state.
- `orewyn:physics/api` is the `Physics` trait in `orewyn-world`, a Rust trait like the other world engine contracts, not a WIT contract: it is called for every move, and no plugin provides it yet. It takes a box and a `BlockReader`, so it knows nothing of players.
- `vanilla:physics` is the crate `orewyn-physics`. It collides and steps up with the arithmetic of the game.
- A world names its provider with the `physics` key. The default world of an empty config uses `vanilla:physics`; a world table that the admin writes has none by default. A world with physics keeps its chunks loaded around players.
- `ponytail:` collision and step-up only, and each state has one shape: that of an empty world, with no entity and no position offset. Friction, fluids, climbing, ice, slime, honey, soul sand, cobweb, powder snow, bubble columns, elytra and creative flight are not modelled; upgrade path: add them when the instance has to predict motion, not only check it.

## Consequences

An existing checkout has to run `cargo xtask extract-data` again. Blocks whose shape depends on the entity or the position, such as powder snow, scaffolding and bamboo, are checked against their default shape.

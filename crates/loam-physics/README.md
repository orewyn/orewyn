# loam-physics

`vanilla:physics`, the first provider of `loam:physics/api` ([ADR 0198](../../docs/adr/0198-collision-shapes-and-vanilla-physics.md)). It moves any box through the collision shapes of vanilla: it stops at blocks and steps up as the game does.

The shapes are read from `reports/collision.json`, which `cargo xtask extract-data` writes. Friction, fluids, climbing, the block effects on movement and elytra flight are not here yet.

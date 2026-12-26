# ADR-0149. Physics is an engine trait over collision shapes taken from vanilla

## Context

Movement needs the collision shape of every block state. Shapes written by hand would drift from the game, and Mojang data is never committed ([ADR-0011](ADR-0011-vanilla-data-not-committed.md)).

## Decision

- `cargo xtask extract-data` runs `crates/orewyn/java/CollisionReport.java` against the vanilla server and writes `reports/collision.json`: the distinct shapes, each a list of boxes, and one shape index for each block state.
- `orewyn:physics/api` is the Rust trait `Physics` in `orewyn-shared`, not a WIT contract: it is called for every move. It takes a box and a `BlockReader`, so it knows nothing of players.
- `vanilla:physics` is the module `orewyn::vanilla::physics`. It collides and steps up with the arithmetic of the game.
- A world names its provider with the `physics` key. The default world of an empty config uses `vanilla:physics`; a world table that the admin writes has none by default. A world with physics keeps its chunks loaded around players.

## Consequences

Each state has one collision shape, that of an empty world with no entity and no position offset, so blocks whose shape depends on those are checked against the default shape. Scaffolding is the exception ([ADR-0214](ADR-0214-player-movement-in-vanilla-physics.md)).

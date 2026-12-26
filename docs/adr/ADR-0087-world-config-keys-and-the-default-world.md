# ADR-0087. World config keys and the default world

## Context

A world must say which providers it uses, its seed and where it is stored.

## Decision

- `[worlds."namespace:name"]` has these keys, among others:
  - `type`: the dimension type ([ADR-0106](ADR-0106-dimension-types-in-the-world-config.md)).
  - `seed`: an integer, text hashed with Java's `String.hashCode`, or empty for a random seed that storage keeps.
  - `generator`: a plugin ID that provides `orewyn:world-gen/api`, or the built-in `orewyn:flat`.
  - `storage`: a built-in storage. `path`: its settings, required when `storage` is set.
  - `lighting`: the built-in `vanilla:lighting`.
  - `spawn`: optional. Without it a generator finds the spawn point.
- `[worlds]` has `view-distance` (default 10, 2 to 32), `save-interval` (default 6000 ticks) and `unload-delay` (default 600 ticks).
- A world with no `generator` is a void world, one with no `storage` keeps its chunks in memory, and one with no `lighting` has full sky light and no block light.
- A config with no world table gets `orewyn:world` with [`orewyn:flat`](ADR-0556-the-core-has-a-flat-generator.md), `vanilla:anvil` at `worlds/world`, `vanilla:lighting`, `vanilla:physics` and `vanilla:mobs`. A table that the config writes keeps exactly the keys it writes, so an empty table is a void world.
- `orewyn-config` checks the shape. Whether a named provider exists and is on is checked at start.

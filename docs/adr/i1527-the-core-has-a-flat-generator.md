# i1527. The core has a flat generator

Status: accepted.

## Context

An instance with no config started in `vanilla:overworld`, and the only flat world was a preset of that generator. [ADR i1525](i1525-orewyn-is-only-the-core.md) moves the vanilla generators to a plugin, so a new instance would have no ground to stand on.

## Decision

- The core has one generator, `orewyn:flat` (module `orewyn::flat`). It writes the layers and the biome of the world and nothing else: no features, lakes or structures.
- It reads the `flat` preset of the world, so `biome` and `flat.layers` configure it, and Anvil stores it as vanilla stores a superflat world. Vanilla opens the folder and continues the same terrain.
- The world of a config with no world table uses it. A stored world in `worlds/world` that was made another way keeps `vanilla:overworld`: any stored world whose preset is not a flat one without features, lakes and structure sets.

## Consequences

- A first start is fast and needs no terrain generation. An admin who wants vanilla terrain writes `generator = "vanilla:overworld"`.
- When `vanilla:overworld` leaves this repository ([#1535](https://github.com/orewyn/orewyn/issues/1535)), the fallback for an old world becomes a start error that names the plugin.
- The core still reads the block and biome registries of `data/vanilla`.

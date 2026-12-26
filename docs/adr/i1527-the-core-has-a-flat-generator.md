# i1527. The core has a flat generator

## Context

The vanilla generators are not in the core ([ADR i1525](i1525-orewyn-is-only-the-core.md)), and a new instance needs ground to stand on.

## Decision

- The core has one generator, `orewyn:flat` (module `orewyn::flat`). It writes the layers and the biome of the world and nothing else: no features, lakes or structures.
- It reads the `flat` preset of the world, so `biome` and `flat.layers` configure it, and Anvil stores it as vanilla stores a superflat world. Vanilla opens the folder and continues the same terrain.
- The world of a config with no world table uses it.

## Consequences

- An admin who wants vanilla terrain names a generator plugin.
- The core reads the block and biome registries of `data/vanilla`.

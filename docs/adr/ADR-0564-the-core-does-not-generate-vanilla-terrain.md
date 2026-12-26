# ADR-0564. The core does not generate vanilla terrain

## Context

The vanilla generators belong in a plugin ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)). They leave before `fallow:world-gen` matches the vanilla recordings.

## Decision

- The core has no `vanilla:overworld`, `vanilla:nether`, `vanilla:end` or part `vanilla:worldgen`. A config that names one of these generators, and a stored world that only they could continue, stop the start and name `fallow:world-gen`. A stored world is such a world when its preset is not a flat one without features, lakes and structure sets.
- `orewyn config import` writes `fallow:world-gen` for the worlds of a vanilla server.
- The core keeps what a running world reads from the world data: block behaviour, features for `/place feature` and tree growth, jigsaw assembly and templates, biome temperature and zoom, and the random sources.
- The arena of the harness ([ADR-0417](ADR-0417-the-arena-is-a-superflat-world.md)), the client check and `cargo xtask compare` use `orewyn:flat`.
- `cargo xtask reference-chunks` stays, because the storage tests read its recordings.

## Consequences

- An instance has vanilla terrain only with a generator plugin, and it can differ from vanilla until the plugin passes the recordings.
- A plugin generator blends new terrain with old chunks and places structures itself, or the world has neither.

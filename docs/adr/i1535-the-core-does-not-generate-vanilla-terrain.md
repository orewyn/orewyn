# i1535. The core does not generate vanilla terrain

Status: accepted.

## Context

[ADR i1525](i1525-orewyn-is-only-the-core.md) moves the vanilla generators to a plugin, and [ADR i1527](i1527-the-core-has-a-flat-generator.md) gave the core its own flat generator. The owner decided to remove the generators before `fallow:world-gen` matches the vanilla recordings.

## Decision

- `vanilla:overworld`, `vanilla:nether`, `vanilla:end` and the part `vanilla:worldgen` are gone. A config that names one of the generators, and a stored world that only they could continue, stop the start and name `fallow:world-gen`.
- `orewyn config import` writes `fallow:world-gen` for the worlds of a vanilla server.
- The core keeps what a running world reads from the world data: block behaviour, features for `/place feature` and tree growth, jigsaw assembly and templates, biome temperature and zoom, and the random sources.
- The arena of the harness ([ADR i0727](i0727-the-arena-is-a-superflat-world.md)), the client check and `cargo xtask compare` use `orewyn:flat`.
- `cargo xtask parity` and the parity tests of the generator are removed. `cargo xtask reference-chunks` stays, because the storage tests read its recordings.

## Consequences

- An instance has vanilla terrain only with a generator plugin. Until `fallow:world-gen` passes the recordings, its terrain can differ from vanilla.
- The removed recordings and parity tests are in the history of this repository, for the plugin to take over.
- A plugin generator blends new terrain with old chunks and places structures itself, or the world has neither.

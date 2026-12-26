# i1174. The world storage trait lives in the instance

Status: accepted

## Context

[ADR i1169](i1169-storage-is-not-a-plugin-contract.md) keeps the typed trait `WorldStorage` but says that the SDK does not offer it. The trait was in `orewyn_shared::world::provider`, and `orewyn::chunks` of the SDK is all of `orewyn_shared::world`. A generator also gets the storage of its world, to blend new terrain with old chunks.

## Decision

- `WorldStorage` and `WorldMeta` live in `orewyn::model::world_storage`, in a crate that the SDK does not depend on.
- `orewyn_shared::world::provider` keeps only what a generator reads of a storage: the trait `OldChunks`, a supertrait of `WorldStorage`. `WorldGenerator::use_storage` takes an `Arc<dyn OldChunks>`.

## Consequences

Plugins cannot name `WorldStorage`, so it can change after the stable release, and no feature flag or list of re-exports has to keep it hidden. `OldChunks` is frozen with `orewyn::chunks`. A storage that holds no old chunks states that with an empty `impl OldChunks`.

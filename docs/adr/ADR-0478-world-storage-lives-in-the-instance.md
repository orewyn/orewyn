# ADR-0478. The world storage trait lives in the instance

## Context

`WorldStorage` is not offered by the SDK ([ADR-0476](ADR-0476-storage-is-not-a-plugin-contract.md)), but a generator gets its world's storage to blend new terrain with old chunks.

## Decision

- `WorldStorage` and `WorldMeta` live in `orewyn::model::world_storage`, in a crate that the SDK does not depend on.
- `orewyn_shared::world::provider` keeps only what a generator reads of a storage: the trait `OldChunks`, a supertrait of `WorldStorage`. `WorldGenerator::use_storage` takes an `Arc<dyn OldChunks>`.

## Consequences

`OldChunks` is frozen with `orewyn::chunks`. A storage that holds no old chunks states that with an empty `impl OldChunks`.

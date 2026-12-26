# i1178. The lighting and upgrade traits live in the instance

Status: accepted

## Context

[ADR i1175](i1175-only-generation-is-a-plugin-engine-contract.md) keeps the typed traits `Lighting` and `WorldUpgrader` but says that the SDK does not offer them. Both were in `orewyn_shared::world::provider`, and `orewyn::chunks` of the SDK is all of `orewyn_shared::world`.

## Decision

`Lighting` lives in `orewyn::model::lighting`, and `WorldUpgrader` with its `UPGRADE_*` constants in `orewyn::model::world_upgrade`, as [ADR i1174](i1174-world-storage-lives-in-the-instance.md) does for `WorldStorage`. The SDK does not depend on that crate.

## Consequences

Plugins cannot name either trait, so both can change after the stable release. `ENTITIES_KEY` stays in `orewyn::chunks`, because a generator writes it.

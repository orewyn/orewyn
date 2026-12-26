# ADR-0480. The lighting and upgrade traits live in the instance

## Context

The SDK does not offer the traits `Lighting` and `WorldUpgrader` ([ADR-0479](ADR-0479-only-generation-is-a-plugin-engine-contract.md)).

## Decision

`Lighting` lives in `orewyn::model::lighting`, and `WorldUpgrader` with its `UPGRADE_*` constants in `orewyn::model::world_upgrade`, in a crate that the SDK does not depend on. `ENTITIES_KEY` stays in `orewyn::chunks`, because a generator writes it.

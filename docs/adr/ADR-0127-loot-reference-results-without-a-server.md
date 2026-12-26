# ADR-0127. Loot reference results are made without a running server

## Context

Expected drops must come from vanilla. A running server needs the EULA and a world, and drops depend on what stands around the origin.

## Decision

- `crates/orewyn/reference/vanilla/LootReference.java` loads the vanilla data pack with the server's loaders and calls its loot classes directly, with a `ServerLevel` that holds only the registries.
- Its output (the drops of every table for fixed seeds, named sequences and chest filling) is committed ([ADR-0104](ADR-0104-recorded-vanilla-results-as-test-data.md)).
- Conditions on entities and the world are tested in Rust against the behaviour read from the classes.

## Consequences

The tests run without Java. Looting, entity and location conditions have no vanilla result. The program reaches private methods, so a new version can break it.

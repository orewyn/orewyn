# 0174. Loot reference results without a server

Status: accepted

## Context

Expected drops must come from vanilla. Running the server needs the EULA accepted and a world, and drops depend on what stands around the origin.

## Decision

- `crates/orewyn/reference/vanilla/LootReference.java` loads the vanilla data pack with the server's loaders and calls its loot classes directly, with a `ServerLevel` that holds only the registries.
- Its output, the drops of every table for fixed seeds, named sequences and chest filling, is committed ([ADR 0133](0133-recorded-vanilla-results-as-test-data.md)).
- Conditions on entities and the world are tested in Rust against the behaviour read from the classes.

## Consequences

The tests run without Java or the server. Looting, entity and location conditions have no vanilla result yet; a later recorder on a running server can add them. The program reaches private methods, so a new version can break it.

# ADR-0126. The loot context is plain borrowed data

## Context

Conditions and functions ask about tools, blocks, entities and the world. The loot engine must not depend on the kernel or the plugin API.

## Decision

- `LootContext` is a struct of optional borrowed values. An entity is a struct with the facts the vanilla tables ask for.
- Only the world at the origin is a trait (`LootWorld`), because its answers depend on an offset and on structure searches.
- A missing value makes the condition false, as vanilla does.

## Consequences

The kernel builds a context without adapters or allocation. A new fact is a new field. A table that asks for a fact the struct lacks fails to load ([ADR-0124](ADR-0124-loot-data-is-read-strictly.md)).

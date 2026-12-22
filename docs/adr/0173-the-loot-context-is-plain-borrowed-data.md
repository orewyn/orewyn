# 0173. The loot context is plain borrowed data

Status: accepted

## Context

Conditions and functions ask about tools, blocks, entities and the world. The crate must not depend on the kernel or on the plugin API.

## Decision

- `LootContext` is a struct of optional borrowed values. An entity is a struct with the facts the vanilla tables ask for.
- Only the world at the origin is a trait (`LootWorld`), because its answers depend on an offset and on structure searches.
- A missing value makes the condition false, as vanilla does.

## Consequences

The kernel builds a context without adapters or allocation. A new fact is a new field. A table from elsewhere that asks for a fact the struct lacks fails to load ([ADR 0171](0171-loot-data-is-read-strictly.md)).

# ADR-0109. `vanilla:upgrade` upgrades old world data

## Context

Storage reads and writes the current format only, so upgrading old worlds is a separate part.

## Decision

- `vanilla:upgrade` is native and implements the typed trait `WorldUpgrader`: `upgrade(kind, data-version, nbt)`, with data as network NBT. The answer is the same for every world.
- `kind` is `chunk`, `level.dat`, `block-entity` or `entities` ([ADR-0263](ADR-0263-entity-data-is-upgraded-as-it-loads.md)).
- It runs one `Fixer` for each DataVersion step, in order. A new vanilla version adds modules and lines in one list and changes no step. All steps share the walk over chunks, block entities and nested item stacks.
- Storage calls it for data older than the current DataVersion and keeps what is about files to itself.

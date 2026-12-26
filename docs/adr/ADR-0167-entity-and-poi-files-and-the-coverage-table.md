# ADR-0167. Entity and POI files, and the entity coverage table

## Context

orewyn reads and writes vanilla's `entities/` and `poi/` region files. Vanilla writes many fields that orewyn does not understand, and nothing may be lost when a chunk is saved again.

## Decision

- Both formats live in `orewyn::storage::anvil` (`entity`, `poi`).
- The entity codec is lossless and cannot fail. Every known name has one NBT type, the one vanilla writes. A field of that type is typed; anything else (a wrong type, another byte than 0 or 1 for a boolean, an empty list) stays in `Entity::extra` and is written back. A family is one module of optional fields, mapped from type IDs in `family.rs`. Unknown types are `Family::Other`.
- The POI codec is strict: a key vanilla does not write is an error, and a POI chunk that orewyn cannot read is kept as it is. The type is kept as its ID string; tickets and ranges come from a table in code that a test compares with the registry.
- Older entity chunks are upgraded ([ADR-0263](ADR-0263-entity-data-is-upgraded-as-it-loads.md)). POI chunks of another `DataVersion` are left alone.
- Every entity type of the registry has a line in `coverage/storage/entity-types.txt`, and a test fails for one that is missing.

## Consequences

A later family is one small module and cannot break round trips. Code that reads a typed field must treat `None` as "vanilla's default or not understood".

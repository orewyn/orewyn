# ADR-0264. Generation writes structure entities from one list

## Context

Structures hold entities of several kinds, such as armour stands, end crystals and mobs.

## Decision

- A decoration's `ChunkData` keeps one list of `StructureEntity` values, and `ChunkChanges` carries what a decoration added to it.
- Generation writes no other entities. Each is written under vanilla's keys, without a UUID.

## Consequences

A new kind of structure entity is a variant and one conversion.

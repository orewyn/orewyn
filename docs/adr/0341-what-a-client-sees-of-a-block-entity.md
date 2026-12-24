# 0341. What a client sees of a block entity

Status: accepted

## Context

A chunk packet lists the block entities of the chunk, each with a type ID and optional data. Most of what a chunk saves must not be sent: a loot table and its seed would tell a client what a chest holds. Vanilla decides per type, in `getUpdateTag`. A new block entity also has default fields that differ per type.

## Decision

The edge sends nothing of a block entity's data unless its type is listed, and then only the keys vanilla sends; a type that is added later sends nothing until it is listed. The type ID comes from the registry report. The data of a new block entity of each block is not written by hand: `crates/orewyn/java/BlockEntityReport.java` asks the server's classes, and `extract-data` stores the answer as typed JSON ([ADR 0340](0340-block-entity-data-is-a-typed-value-until-storage-encodes-it.md)).

## Consequences

A wrong or missing entry hides data from a client and never leaks it. A trial spawner and a vault build their update data from live state in vanilla; orewyn sends what is saved until something runs them.

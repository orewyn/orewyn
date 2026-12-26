# ADR-0196. A client gets only the listed keys of a block entity

## Context

Most of what a chunk saves must not be sent: a loot table and its seed would tell a client what a chest holds.

## Decision

The edge sends nothing of a block entity's data unless its type is listed, and then only the keys vanilla sends. The type ID comes from the registry report. The data of a new block entity of each block is not written by hand: `crates/orewyn/java/BlockEntityReport.java` asks the server's classes, and `extract-data` stores the answer as typed JSON ([ADR-0195](ADR-0195-block-entity-data-is-a-typed-value-until-storage-encodes-it.md)).

## Consequences

A wrong or missing entry hides data from a client and never leaks it. Vanilla builds the update data of a trial spawner and a vault from live state; orewyn sends what is saved.

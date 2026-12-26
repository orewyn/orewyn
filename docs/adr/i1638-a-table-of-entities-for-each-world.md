# i1638. Each world has a table of entities of its own

Status: accepted

## Context

[ADR i1515](i1515-entities-indexed-by-role.md) indexed the entities of all worlds by role in one map, and left a table for each world open. A step that wanted one world read the whole map and compared names, and the split of the tick by world ([issue 1517](https://github.com/orewyn/orewyn/issues/1517)) cannot hand one world's entities to a thread while they are rows of a shared map.

## Decision

`kernel/entities/table/worlds.rs` holds one `Table`, with its role index, for each world, and the slot of the table that holds each entity. A step asks for the entities of a world, or for those of a world with a role, and gets them in ID order. What visits all worlds goes by the name of the world, then by ID; the selectors of commands sort by ID as before. `get` by ID needs no world.

The world of an entity is private: only `Entities::move_to` changes it, and moves the row with it.

A world's table is taken out and put back as one value, which reads no row. The slots by ID stay where they are, so a table that is away must come back with the same entities; [issue 1651](https://github.com/orewyn/orewyn/issues/1651) adds the list of what came and went.

## Consequences

A read of one world costs that world's entities. A look up by ID is one look up more. With one world nothing changes in order; with several, what a step does to entities of different worlds in one tick happens world by world.

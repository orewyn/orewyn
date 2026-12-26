# ADR-0586. Each world has a table of entities of its own

## Context

A step that wants one world must not read all entities, and a world's entities can go to a thread only when they are not rows of a shared map.

## Decision

`kernel/entities/table/worlds.rs` holds one `Table`, with its role index ([ADR-0551](ADR-0551-entities-indexed-by-role.md)), for each world, and the slot of the table that holds each entity. A step asks for the entities of a world, or those of a world with a role, and gets them in ID order. What visits all worlds goes by the name of the world, then by ID; the selectors of commands sort by ID. `get` by ID needs no world.

The world of an entity is private: only `Entities::move_to` changes it, and moves the row with it.

A world's table is taken out and put back as one value, which reads no row. The slots by ID stay where they are, so a table that is away must come back with the same entities.

## Consequences

A look up by ID is one look up more. What a step does to entities of different worlds in one tick happens world by world.

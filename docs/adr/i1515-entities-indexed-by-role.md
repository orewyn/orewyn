# i1515. Entities are indexed by role

Status: accepted

## Context

All entities of all worlds are in one map ordered by ID. Each step of the tick found its subjects by reading the whole map, so a tick cost every step times every entity, also for a role that no entity has. The components of the store hold what plugins read; the kernel's own entity data is not there.

## Decision

`kernel/entities/table.rs` holds the map and, for each role that a step asks for (lives on physics, loose, thrown, spawned by the cycle, wounded, under an effect, aging, angry, picks up, leashed, ridden), the IDs of the entities that have it, in ID order. The index is not kept by the callers: a row that was handed out to be changed is looked at again before the next answer. Debug builds compare each answer with a read of the whole map. The index stays beside the store, not in store columns.

## Consequences

A step visits only its own entities, in the same order as before. A role that steps ask for is one line in `Role`. Changing an entity costs a later look at its roles. A change through `iter_mut_in_place` is not looked at, so it must not change what a role reads.

Still to do (issue 1515): a table for each world behind a world number, chunk buckets, and one mark per tick of which chunks are simulated.

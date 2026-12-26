# ADR-0551. Entities are indexed by role

## Context

A tick step that reads every entity to find its subjects costs every step times every entity.

## Decision

The entity table keeps, for each role that a step asks for, the IDs of the entities that have it, in ID order. Callers do not maintain the index: a row that was handed out to be changed is looked at again before the next answer. Debug builds compare each answer with a read of the whole map. The index stays beside the store, not in store columns.

## Consequences

A change through `iter_mut_in_place` is not looked at, so it must not change what a role reads.

# ADR-1639. The table of a world finds its entities by section

## Context

Projectiles, splashes, clouds, hooks, explosions and pistons read every entity of a world to find the few near a place, so each cost grows with entities that are far away.

## Decision

Each table of a world ([ADR-0586](ADR-0586-a-table-of-entities-for-each-world.md)) keeps the positions of its entities in a `SpatialGrid` ([ADR-0164](ADR-0164-spatial-grid-and-tracking.md)), in cells of one section. It learns of a move as it learns of a changed role ([ADR-0551](ADR-0551-entities-indexed-by-role.md)): an entity that was handed out to be changed is looked at again before the next answer. No caller keeps the index.

`Table::near` answers which entities may touch a box, in ID order. The box it takes an entity for is the largest that a step uses, and at least a player's. A query looks further than its box by a fixed margin, so that it finds what reaches in from a neighbouring section; the few entities whose box is larger than the margin are looked at by every query. A debug build compares each answer with a read of the whole table.

The grids of entity tracking are not used: they hold the positions of the last tracking, and a step needs those of now.

## Consequences

An entity that moves costs an update of the grid before the next query. A query gives more than the caller's box holds, so the caller still tests the box that it means. A position that is written other than through `get_mut` or a mutable iteration is not seen.

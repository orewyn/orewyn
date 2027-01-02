# ADR-1640. A search by a box of its own asks what is close

## Context

`Table::near` ([ADR-1639](ADR-1639-entities-indexed-by-section.md)) answers for one box of each entity: the one it has now. Some steps test another: the box of the grown type for a baby, the one that a mob spawned with, the one that a ray hits, or the open shell of a shulker. Such a step would miss an entity that `near` leaves out.

## Decision

`Table::close` gives the entities around an area without a test of their box, in the order of their IDs. Its answer holds every entity of which any box that a step uses touches the area. The sections count an entity as large by the largest of these boxes. A step that searches near a place asks `near` or `close`, and never reads the whole world.

These read every entity of a world or of all worlds, because their answer is about every one: saving, publishing, the item census, the caps of the spawn cycle, what all mobs of a world sense in common, the sensor queries of a tick, commands, and the steps on claimed blocks.

## Consequences

`close` gives more than the area holds, so the caller always tests its own box. A step with a new kind of box adds it to `widest`, or `close` may miss an entity.

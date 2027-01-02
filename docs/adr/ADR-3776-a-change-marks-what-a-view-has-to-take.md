# ADR-3776. A change marks what a view has to take

## Context

The kernel publishes a view after each intake ([ADR-0578](ADR-0578-plugins-read-a-published-view.md)), up to thousands of times a second with many players, and most change nothing that plugins read. It found that out by comparing every table, and by looking at the progress of every player.

## Decision

The first change of a table's value marks the table and its worlds, and a change of a player's statistics or advancements names that player. A publication with no mark returns after one read, takes the unchanged tables from the last publication without locking them, and copies the progress of the named players only.

## Consequences

- A new table goes into the list in `worlds/view/tables.rs`, which connects its mark. A table that is left out never shows in a new view.
- A value of progress that a plugin reads is changed through `Shared::lock`, which names the player on a mutable access.
- A mutable access that changes nothing counts as a change, as it did when a view compared pointers.

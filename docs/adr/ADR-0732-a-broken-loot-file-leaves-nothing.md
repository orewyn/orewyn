# ADR-0732. A loot file of a pack that cannot be read leaves nothing under its name

## Context

[ADR-0708](ADR-0708-data-packs-give-what-vanilla-reloads.md) loads the loot tables, predicates and item modifiers of data packs. The loot engine reads vanilla's files strictly, and a pack's files are untrusted and use types that the engine does not know.

## Decision

A pack's file is read as strictly as vanilla's, but one that fails is named in the log and left out. As in vanilla, the vanilla file that it replaces does not come back, nor does one that a filter hides. What names such a table gets no items from it, a condition of such a predicate is never true, and such an item modifier changes nothing. A table of a pack that names itself is loaded with a warning, and a roll stops at 64 tables inside each other. What the files of packs copy into tables and list from tags is at most 16 MiB, names go 32 deep, and conditions and functions 96.

## Consequences

A table with a key that vanilla would ignore is left out. A new condition or function needs engine support before a pack can use it. A pack whose predicates copy more than the limit loses the ones past it, with a warning.

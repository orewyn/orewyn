# ADR-0712. An `nbt` part of a book reads the form that a save writes

## Context

[ADR-0704](ADR-0704-books-are-filled-in-on-their-nbt.md) left `nbt` components as written, because the instance had no NBT paths and no NBT of a running entity.

## Decision

- `orewyn-model` has NBT paths, as far as reading goes.
- The data of an entity or a player is what a save would write for it at that tick, through the `DataFormat` trait of the storage format. There is no second NBT writer for running entities.
- A block's data is its stored block entity with its position. A command storage reads as empty.
- A book is marked as resolved at its first reading, whatever it holds.

## Consequences

- A key that orewyn does not save is missing from the data. A new saved key shows up in books without more work.
- The `UUID` and `SelectedItem` of a player, and the `Health` of a mob that was not hurt, are added to the saved form.

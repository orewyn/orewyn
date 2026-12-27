# ADR-0707. A lectern fills in a book when its block entity is written, not when a chunk is read

## Context

Vanilla fills in the book of a lectern when the lectern loads its data, but only once the block entity is in a world. `setblock`, `fill`, a placed structure and a placed item load data into a block entity that is in a world. A chunk read from disk loads it before that, so its lectern keeps the book as saved.

## Decision

- The book is filled in where the instance writes a block entity into a loaded chunk.
- A lectern that is read with its chunk is not filled in.
- This adds to [ADR-0704](ADR-0704-books-are-filled-in-on-their-nbt.md).

## Consequences

- A selector in the lectern of a saved world stays as written, as in vanilla.

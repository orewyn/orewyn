# ADR-0322. A clone of a chunk shares its parts until one is written

## Context

Readers hold a loaded chunk while the kernel changes it, so the first change in a tick clones the chunk. A clone of every part costs tens of kilobytes for one block.

## Decision

A clone of a chunk shares its parts, and a write copies only the part that it changes. A paletted container shares its palette and storage, each block of light and each heightmap is shared by itself, and the two light layers, the block entities, the entities, the placed entities, the plugin data and `opaque` are each behind `Shared`. `Shared` reads as its value and copies it only through `make_mut`.

## Consequences

- A published chunk never changes under a reader, as before.
- A write to a `Shared` part says so with `make_mut`. Code that compiles against the chunk model of `orewyn-shared` changes where it writes one of these parts.
- A write to a section whose blocks are shared checks that it is the only owner, also when it is.
- The first write to a map of block entities or entities that a reader holds copies the whole map.
- A generation or light step still takes its own spine of the chunk that the world holds.

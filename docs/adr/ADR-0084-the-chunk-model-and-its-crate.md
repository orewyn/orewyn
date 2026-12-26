# ADR-0084. One chunk model, shared by generation, storage, light and the edge

## Context

Generation, storage and lighting are separate providers, and the edge copies chunk sections to the wire, so they need one model that none of them owns. The kernel must not reach Java packet types ([ADR-0005](ADR-0005-one-protocol-variant-behind-the-edge.md)).

## Decision

- The model is `orewyn_shared::world`. It has no I/O and no threads, and knows no Java packet types. Generation, storage and light code depend on it, not on each other.
- A chunk is a column of chunk sections between the minimum and maximum height of a dimension. A "chunk section" is 16 by 16 by 16 blocks.
- A chunk section holds two paletted containers: 4096 block states and 4096 biomes ([ADR-0095](ADR-0095-biomes-are-stored-for-each-block.md)). The palette rules are vanilla's `PalettedContainer` rules, so the edge copies a container to the wire. Blocks use a single value, a linear palette up to 4 bits (never fewer than 4), a hash palette up to 8 bits and global IDs above. Biomes use the same kinds with a linear palette up to 4 bits. A palette never shrinks on a write. No packed value crosses a 64-bit word.
- Heightmaps are the six vanilla types, stored as the height above the bottom of the dimension of the first free block.
- Sky and block light are kept for each chunk section plus one below and one above. A section of light is `Unlit`, `Uniform(level)` or 2048 bytes, so "not lit yet" differs from "all zero".
- Block entities are a position and an NBT compound as bytes (binary, big-endian, unnamed root).
- Data that orewyn does not understand is kept as an opaque NBT compound. Storage writes it back unchanged.
- The statuses, in order, are `empty`, `biomes`, `noise`, `surface`, `carvers`, `features`, `light` and `full`. A generator gives a `StatusPlan`: for each step, the status it reaches, how many chunks around it the step reads and the status they must have. The kernel loads those neighbours, so a generator never asks for a chunk.
- A position outside a container or a chunk gives 0 or `None`, never a panic.

## Consequences

A change to a palette rule changes the wire and needs a test against vanilla values.

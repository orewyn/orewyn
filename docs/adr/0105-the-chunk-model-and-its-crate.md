# 0105. The chunk model and its crate

Status: accepted

## Context

The overworld milestone sends chunks to the client, loads them from Anvil and generates them. Generation, storage and lighting are separate foundations that third parties can replace, so they need one shared model of a chunk that none of them owns. The edge needs the model too, to copy chunk sections to the wire without repacking. The kernel must not reach `orewyn-protocol` ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)), so the model cannot depend on it.

## Decision

- New crate `orewyn-world`. It has no I/O and no threads, and it knows no Java packet types. Its dependencies are `serde_json` (to read the block report) and `thiserror`. Generation, storage and light code depend on it, not on each other. The layering check forbids it from reaching `orewyn-protocol` and Wasmtime.
- A chunk is a column of chunk sections between the minimum and maximum height of a dimension. "Chunk section" is the 16 by 16 by 16 part; "section" alone stays the 8 by 8 chunk area of regions ([ADR 0065](0065-region-merge-split-and-keys.md)).
- A chunk section holds two paletted containers: 4096 block states and 4096 biomes (one for each block; see [ADR 0119](0119-biomes-are-stored-for-each-block.md)). The palette rules are vanilla's `PalettedContainer` rules, so the edge can copy a container to the wire: a single value (no storage), an indirect palette, or global IDs. Blocks use a linear palette up to 4 bits (never fewer than 4), a hash palette up to 8 bits and global IDs above that; biomes use a linear palette up to 4 bits, a hash palette up to 8 bits and global IDs above that. A palette never shrinks on a write, as in vanilla. Values are packed so that none crosses a 64 bit word.
- Heightmaps: the six vanilla types, stored as the height above the bottom of the dimension of the first free block, as vanilla stores it.
- Light: sky and block light for each chunk section plus one below and one above. A section of light is `Unlit`, `Uniform(level)` or 2048 bytes of data, so "not lit yet" is a different value from "all zero".
- Block entities are a block position and an NBT compound as bytes (binary, big-endian, unnamed root). NBT is bytes in this crate because the NBT type lives in `orewyn-protocol`. The edge and `vanilla:anvil` parse the bytes.
- A chunk carries the data that orewyn does not understand (unknown NBT keys, scheduled ticks, upgrade data) as an opaque NBT compound. Storage writes it back unchanged. orewyn never edits it.
- A status is one of `empty`, `biomes`, `noise`, `surface`, `carvers`, `features`, `light` and `full`, in that order. A generator gives a `StatusPlan`: for each step, the status it reaches, how many chunks around it the step reads and the status those chunks must have. The kernel loads the neighbours from the plan, so a generator never asks for a chunk.
- A position outside a container or a chunk gives 0 or `None` and never a panic.

## Consequences

The model is one place to test: property tests check that a container gives back what was written for any sequence of writes, and that its palette kind changes at the vanilla entry counts. Opaque data and block entities as bytes keep Anvil round trips lossless without a second NBT type. A change to a palette rule changes the wire, so it needs a test against vanilla values.

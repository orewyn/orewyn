# 0263. Region saves share their syncs, and loads keep the palette on disk

Status: accepted
Date: 2026-12-22

## Context

Converting a chunk of generated terrain to and from NBT took about 0.55 ms to load and 0.78 ms to save, almost all of it in writing and reading paletted containers one entry at a time. Each saved chunk also synced its region file twice.

## Decision

- Containers are read and written whole (`orewyn_shared::world::{pack, unpack}`, `PalettedContainer::first_seen`), a palette entry at a time.
- A loaded container keeps the palette and the packed words of the disk up to 256 entries, unused entries included, as vanilla does. It used to build a new palette, which changed the order of the palette that the client got.
- A save writes the data of a batch of chunks, syncs once, points the header at them, and syncs again (`RegionFile::write_chunks`). Old sectors are free only after the second sync. `AnvilStorage` encodes 64 chunks at a time.
- zlib in region files is `zlib-rs` through `flate2`, at level 6 as before. It is pure Rust.

## Consequences

- About 0.06 ms to turn NBT into a chunk and 0.14 ms to turn a chunk into NBT, on one core.
- A crash in the middle of a batch leaves every chunk either old or new, as before. It can leave several chunks old where the single write left one.
- The bytes of a region file differ from before (another compressor), and vanilla reads them as before.

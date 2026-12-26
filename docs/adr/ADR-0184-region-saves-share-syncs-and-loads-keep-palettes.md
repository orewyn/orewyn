# ADR-0184. Region saves share their syncs, and loads keep the palette on disk

## Context

Saving and loading chunks was dominated by reading and writing palettes one entry at a time, and each saved chunk synced its region file twice.

## Decision

- Paletted containers are read and written whole, a palette entry at a time.
- A loaded container keeps the palette and the packed words of the disk up to 256 entries, unused entries included, as vanilla does.
- A save writes the data of a batch of chunks, syncs once, points the header at them, and syncs again (`RegionFile::write_chunks`). Old sectors are free only after the second sync. `AnvilStorage` encodes 64 chunks at a time.
- zlib in region files is `zlib-rs` through `flate2`, at level 6. It is pure Rust.

## Consequences

A crash in the middle of a batch leaves every chunk either old or new, but can leave several old.

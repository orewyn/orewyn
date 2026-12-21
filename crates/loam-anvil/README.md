# loam-anvil

Purpose: Anvil, the world format of Java Edition. Reads and writes region files (`r.<x>.<z>.mca`) and the chunk NBT inside them. It is the storage half of `vanilla:anvil` (milestone 0.1.0, track C).

Public API: `RegionFile` (open, `read_chunk`, `read_nbt`, `write_chunk`, `delete_chunk`, `chunks`, `timestamp`), `Compression`, `AnvilError`.

What it handles:

- The 8 KiB header (1,024 locations and 1,024 timestamps) and 4 KiB sectors.
- gzip, zlib, no compression and LZ4 (the lz4-java block stream that vanilla writes). A custom compression (127) is refused with the chunk's name.
- Chunks of 256 sectors or more in the external `c.<x>.<z>.mcc` file, as vanilla does.
- Writes go to free sectors first, then one header entry swaps to them, then the old sectors are freed. A crash leaves the old chunk or the new one, never a half-written chunk ([ADR 0102](../../docs/adr/0102-the-anvil-crate-and-the-region-write-order.md)).
- A header entry that points outside the file is an error for that chunk only.

Not yet here: the chunk model conversion, `level.dat` and `session.lock` (they wait for `loam-world`).

Depends on `loam-protocol` for NBT only; it knows no packets. Must not depend on the kernel, the edge or the host.

Tests: unit tests, property tests (no two chunks share a sector after any writes and deletes; every chunk reads back) and the fuzz target `anvil_region` in `fuzz/`.

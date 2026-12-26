# 0102. The Anvil crate and the region write order

Status: accepted

## Context

The overworld milestone stores worlds in Anvil, so that vanilla and orewyn open each other's worlds. The container (region files, compression, `.mcc` files) is independent of the chunk model, which is built in parallel by another track. A chunk must never be left half written, also after `kill -9`.

## Decision

- New crate `orewyn-anvil` holds the region file format. It reads and writes chunk bytes and chunk NBT, and later converts them to and from the chunk model of `orewyn-world`.
- NBT: it reuses the NBT types of `orewyn-protocol` and the new `NbtCompound::encode_named` and `decode_named` (stored NBT has a root name; network NBT has none). NBT is a format that disk and wire share, not a Java packet type, so `orewyn-anvil` joins the crates that may depend on `orewyn-protocol` ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)). `ponytail:` one NBT implementation for both. Upgrade path: move NBT into its own crate if a third user needs it without the protocol.
- Write order for one chunk: write the new data to free sectors (the old sectors stay marked used), sync, write the location and the timestamp, sync, then free the old sectors. A chunk of 256 sectors or more goes to `c.<x>.<z>.mcc`, written to a temporary file and renamed first, with a one-byte stub in the region file.
- A header entry that points outside the file is an error for that chunk and does not stop the region. Compression 127 (custom) and unknown types are refused with the chunk's coordinates.
- LZ4 is the lz4-java block stream, as vanilla writes it, built from `lz4_flex` blocks and an xxHash32 checksum.

## Consequences

A crash during a write leaves either the old or the new chunk, at the cost of some free sectors until the next write reuses them. `orewyn-anvil` has a dependency on the protocol crate that the layering check allows for it alone.

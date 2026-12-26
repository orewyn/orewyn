# ADR-0081. Anvil region writes never leave a chunk half written

## Context

Vanilla and orewyn open each other's worlds, and a chunk must survive `kill -9`.

## Decision

- The region file format is in `orewyn::storage::anvil`. It uses the NBT types of `orewyn::wire`, which the protocol shares.
- Write order for one chunk: write the new data to free sectors while the old sectors stay marked used, sync, write the location and the timestamp, sync, then free the old sectors.
- A chunk of 256 sectors or more goes to `c.<x>.<z>.mcc`, written to a temporary file and renamed first, with a one-byte stub in the region file.
- A header entry that points outside the file is an error for that chunk and does not stop the region.
- Compression 127 (custom) and unknown types are refused with the chunk's coordinates.
- LZ4 is the lz4-java block stream, as vanilla writes it.

## Consequences

A crash during a write leaves the old or the new chunk. Some sectors stay free until a later write reuses them.

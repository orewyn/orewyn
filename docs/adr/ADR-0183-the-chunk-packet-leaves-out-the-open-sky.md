# ADR-0183. The chunk packet leaves out the open sky and counts blocks by words

## Context

The open sky above the terrain was most of a chunk packet. The vanilla server sends no sky light above the terrain, and a client takes every section above the highest one it was sent as fully lit.

## Decision

- The edge sends sky light up to the highest layer that is not `Uniform(15)` and names no layer above it in either mask. A fully lit layer below a layer that is not is still sent.
- A light update after a block change sends every layer that changed, the open sky as well: a client keeps what it holds for a layer that a packet leaves out.
- For the same reason a chunk that goes to a client a second time is dropped there first: the edge keeps the positions of the chunks that each client holds and sends `forget_level_chunk` before the chunk packet.
- Blocks and fluids of a section are counted with `PalettedContainer::count`, a word of storage at a time, without unpacking.
- The compression level stays 6: a chunk is compressed once for all the players that see it, so lower levels cost more in bytes than they save.
- The test client reads light as a client does.

## Consequences

A proxy or tool that expects a sky light layer for every chunk section must read the masks.

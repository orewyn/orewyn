# 0262. The chunk packet leaves out the open sky and counts blocks by words

Status: accepted
Date: 2026-12-22

## Context

A chunk packet of generated terrain was 57 kB before compression. 32 kB of it was sky light of the 16 layers above the terrain, all 15. Building the packet took 0.08 ms, most of it to count the blocks and fluids of each chunk section: every section was unpacked into 4096 entries to count two kinds of them.

The vanilla server sends no sky light above the terrain. A capture of its traffic (`cargo xtask capture`) shows it: in a flat world no chunk packet names a sky light layer above the one over the terrain. A client takes every chunk section above the highest one it was sent as fully lit (`SkyLightSectionStorage`), and makes the layer itself when a block is placed there.

## Decision

- The edge sends sky light up to the highest layer that is not `Uniform(15)` and names no layer above it in either mask. A fully lit layer below a layer that is not is still sent: a client would read it from the layer above.
- A light update after a block change ([ADR 0196](0196-light-updates-relight-chunks.md)) sends every layer that changed, the open sky as well: a client keeps what it holds for a layer that a packet leaves out.
- For the same reason a chunk that goes to a client a second time is dropped there first. The edge keeps the positions of the chunks that each client holds and sends `forget_level_chunk` before the chunk packet. The kernel sends a chunk again only when a change could not be delivered.
- `PalettedContainer::count` counts the entries whose value a caller accepts, a word of storage at a time: for each palette index that is wanted, the entries that equal it are found in a whole word with three operations and counted with `count_ones`. `for_each_value` is gone; the packet was its only caller.
- The buffers of the packet are sized before they are filled.
- The compression level stays 6. Measured on these packets with libdeflate: level 4 takes 0.13 to 0.18 ms instead of 0.17 to 0.29 ms and gives 5 to 7 % more bytes; level 1 takes 0.11 to 0.13 ms for 11 to 15 % more bytes. A chunk is compressed once for all the players that see it, so the processor time buys less than the bytes cost.
- The test client reads light as a client does: above the highest sky light layer of a packet is open sky.
- The measurement is `packet_cost` in `crates/loam-server/tests/chunk_cost.rs`. `crates/loam-net/reference/DeflateBench.java` compresses the same packets as the vanilla server does.

## Consequences

One core, for each chunk of lit terrain without features, in three places of seed 1.

| | Ocean | Land | Coast |
|---|---|---|---|
| Packet before compression, before | 57 kB | 57 kB | 57 kB |
| Packet before compression, now | 35.9 kB | 39.7 kB | 44.9 kB |
| Build the packet, before | 0.077 ms | 0.084 ms | 0.081 ms |
| Build the packet, now | 0.009 ms | 0.009 ms | 0.011 ms |
| Frame and compress, once for all players | 0.167 ms | 0.228 ms | 0.292 ms |
| Vanilla `Deflater`, for each player | 0.385 ms | 0.583 ms | 0.984 ms |
| Bytes on the wire, Loam and vanilla | 1,971 and 1,994 | 2,811 and 2,802 | 4,505 and 4,486 |

- For the first player that sees a chunk, the packet costs 2.2 to 3.2 times less than the vanilla server's compression alone. For each further player it costs a copy, and encryption in online mode.
- 5 times for one player is not reached at level 6 with the same bytes.
- A proxy or tool that expects a sky light layer for every chunk section must read the masks, as a client does.

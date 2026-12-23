# 0155. One zlib compressor for each core

Status: superseded by [0150](0150-libdeflate-and-batched-writes.md) for the mechanism; the rule stays: no compressor for each packet

## Context

`frame::encode` made a new zlib compressor for each compressed packet. Its state is 353 KB. In `core:worlds`, the join packet names every world, so between 16 and 32 worlds it passes the compression threshold, and each of the 8 players allocated one compressor more. The fit read this step as quadratic `alloc-bytes`.

## Decision

`orewyn-net` holds one compressor for each core, all made at the first compressed packet, and resets one for each packet. A compressor for each thread was tried: what the instance allocates then depends on which threads compress, and runs differ by 340 KB. A compressor for each connection would add 353 KB to each player.

## Consequences

A compressed packet allocates no compressor. The bytes on the wire are the same. The compressors use about 350 KB for each core. A thread that finds every compressor busy waits for one. Decompression still makes a decompressor for each packet; serverbound packets above the threshold are rare.

Since [ADR 0150](0150-libdeflate-and-batched-writes.md) the compressors are libdeflate's, kept the same way: one for each core, made at the first use. The decompressor is one for each thread; its state is a few kilobytes.

# ADR-0115. Packets are compressed with libdeflate and written in batches

## Context

Compression and one socket write per frame were a large part of the CPU cost, against a target of twice the Java server's efficiency.

## Decision

- `orewyn::net` compresses and decompresses with libdeflater, in one call for each packet, at level 6, the level of a vanilla server.
- There is one compressor and one decompressor for each thread, never one for each packet or connection.
- A data length that the compressed bytes cannot reach (over 1032 times their length) is refused before the output is allocated.
- A `Connection` keeps one write buffer: `queue_frame` frames and encrypts into it and `flush` writes it in one call. `queue_encoded` takes an already built frame, so a packet for many clients is compressed once. The buffer gives back its memory after a flush over 64 KiB.
- A frame's length reserves 4 KiB, or as much as has arrived if that is more.
- The C build step is accepted. flate2 is a dev-dependency only, to prove that another zlib reads orewyn's frames and the reverse.
- AES/CFB8 uses the `aes` and `cfb8` crates.

## Consequences

libdeflate has no streaming API. Nothing in the protocol needs one: a frame is at most 2 MiB and a packet at most 8 MiB.

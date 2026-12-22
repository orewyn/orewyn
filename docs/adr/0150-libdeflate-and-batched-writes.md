# 0150. Packet compression with libdeflate, and frames that leave in batches

Status: accepted

## Context

[ADR 0009](0009-dependencies.md) chose flate2 over libdeflater to avoid a C build step. The design ([performance](../design/performance.md)) names libdeflate, and the efficiency target of the project is at least twice the Java server. Measured on the 4-core Xeon at 2.3 GHz with `cargo bench -p loam-net`, `frame::encode` and `frame::decode` on flate2 1.1.11, level 6:

| Payload | Compress, flate2 | Compress, libdeflate | Decompress, flate2 | Decompress, libdeflate |
|---|---|---|---|---|
| 1 KiB | 28.4 µs | 11.5 µs | 5.5 µs | 1.9 µs |
| 16 KiB | 402 µs | 88.5 µs | 18.5 µs | 10.6 µs |
| 256 KiB | 5.85 ms | 1.23 ms | 268 µs | 96.8 µs |

The old path also built an encoder and three vectors for each frame, and wrote each frame to the socket on its own: a chunk batch of 66 packets was 66 `write` calls.

## Decision

- `loam-net` compresses and decompresses with libdeflater (libdeflate 1.x), in one call for each packet: both lengths are known, which is libdeflate's case. The level stays 6, the level of a vanilla server, so the bytes on the wire stay comparable.
- One compressor for each core, all made at the first compressed packet, as [ADR 0155](0155-one-compressor-for-each-core.md) decided for the old compressor: with one for each thread, what the instance allocates depends on which threads compress. One decompressor for each thread (`thread_local`); its state is a few kilobytes. Neither belongs to a connection, so memory does not grow with the players.
- A data length that the compressed bytes cannot reach (over 1032 times their length, the limit of deflate) is refused before the output is allocated.
- A `Connection` keeps one write buffer. `queue_frame` frames and encrypts into it, `flush` writes it in one call, and `write_frame` is both. `queue_encoded` takes a frame that `frame::encode` built, so a packet for many clients is compressed once; only the encryption is done for each client. The buffer gives back its memory after a flush over 64 KiB.
- The C build step is accepted: the workspace already needs a C compiler for aws-lc-rs (ADR 0009). flate2 stays as a dev-dependency of `loam-net`: a test proves that another zlib reads Loam's frames and that Loam reads its frames.
- AES/CFB8 stays on the `aes` and `cfb8` crates. Encryption runs at 64 MiB/s on this machine with AES-NI, which is the floor: every byte needs one AES block that depends on the byte before it, about 36 cycles. Decryption could run eight blocks at once (measured 430 MiB/s with a hand-written loop), but a client sends too little for that to matter. `ponytail:` do it if a benchmark ever shows inbound decryption.

## Consequences

- Compression costs 2.5 to 4.7 times less CPU and decompression 1.7 to 2.9 times less, with frames within a few percent of the same size.
- Measured over loopback with a 12 kB chunk-like packet, 64 in a batch: 4.2 ms with one write for each frame, 3.3 ms queued with one flush, 0.29 ms when the frames were built once and queued with `queue_encoded`. The edge does not use the last two yet: it encodes and compresses each chunk for each player ([performance](../design/performance.md)).
- A packet of 256 to about 1,000 bytes still costs 7 to 11 µs to compress: resetting the match finder is the cost, as it is in zlib. A higher `compression-threshold` trades bytes for that time.
- libdeflate has no streaming API. Nothing in the protocol needs one: a frame is at most 2 MiB and a packet at most 8 MiB.

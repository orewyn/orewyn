# 0150. Packet compression with libdeflate, and frames that leave in batches

Status: accepted

## Context

[ADR 0009](0009-dependencies.md) chose flate2 over libdeflater to avoid a C build step. The design ([performance](../design/performance.md)) names libdeflate, and the efficiency target of the project is at least twice the Java server. Measured on the 4-core Xeon at 2.3 GHz with `cargo bench -p orewyn-net`, `frame::encode` and `frame::decode` on flate2 1.1.11, level 6:

| Payload | Compress, flate2 | Compress, libdeflate | Decompress, flate2 | Decompress, libdeflate |
|---|---|---|---|---|
| 1 KiB | 28.4 µs | 11.5 µs | 5.5 µs | 1.9 µs |
| 16 KiB | 402 µs | 88.5 µs | 18.5 µs | 10.6 µs |
| 256 KiB | 5.85 ms | 1.23 ms | 268 µs | 96.8 µs |

flate2 can also run on zlib-rs, which is pure Rust. Measured in a scratch crate on a chunk-like payload (palette indices of layered terrain with noise), compressor reused, level 6 unless said:

| | 16 kB: time, size | 64 kB: time, size | Inflate 16 kB / 64 kB |
|---|---|---|---|
| flate2 on miniz_oxide (before) | 194 µs, 1,246 B | 915 µs, 4,700 B | 11.5 µs / 30.5 µs |
| flate2 on zlib-rs | 104 µs, 1,152 B | 528 µs, 4,306 B | 13.2 µs / 39.2 µs |
| libdeflate | 73 µs, 1,315 B | 366 µs, 5,067 B | 5.9 µs / 12.7 µs |
| libdeflate, level 7 | 119 µs, 1,192 B | 513 µs, 4,490 B | |

So libdeflate is the fastest at level 6 but about 15 % larger than zlib-rs on this payload; at equal size the two compress at the same speed, and libdeflate inflates two to three times faster. On the less regular payload of the bench, libdeflate is 2.5 times faster than zlib-rs at equal size. The payload is synthetic. On 26 real chunk packets of `vanilla:overworld` with light (77 kB each before compression, captured from the `vanilla_world` test), level 6: libdeflate 337 µs and 4,717 bytes a packet, zlib-rs 363 µs and 4,768 bytes. Another sample of 36 packets, measured by another thread, had zlib-rs 20 % faster at the same size. So on chunks the two are equal within the samples, and libdeflate leads on short packets (1 KiB: 11.6 µs against 22 µs) and on inflating.

The old path also built an encoder and three vectors for each frame, and wrote each frame to the socket on its own: a chunk batch of 66 packets was 66 `write` calls.

## Decision

- `orewyn-net` compresses and decompresses with libdeflater (libdeflate 1.x), in one call for each packet: both lengths are known, which is libdeflate's case. The level stays 6, the level of a vanilla server, so the bytes on the wire stay comparable.
- One compressor and one decompressor for each thread (`thread_local`), not for each connection. A compressor's state is hundreds of kilobytes; memory grows with the I/O threads and not with the players. Compression never crosses an `await`, so a thread's compressor is never shared. This replaces the pool of one flate2 compressor for each core of [ADR 0155](0155-one-compressor-for-each-core.md), which chose a pool because a compressor made by whichever thread compressed first moved the allocation counters by 340 KB between runs. libdeflate allocates its state in C, outside the counting allocator, so the counters no longer see it; the memory itself is one state for each I/O thread, and the runtime has one I/O thread for each core.
- A data length that the compressed bytes cannot reach (over 1032 times their length, the limit of deflate) is refused before the output is allocated.
- A `Connection` keeps one write buffer. `queue_frame` frames and encrypts into it, `flush` writes it in one call, and `write_frame` is both. `queue_encoded` takes a frame that `frame::encode` built, so a packet for many clients is compressed once; only the encryption is done for each client. The buffer gives back its memory after a flush over 64 KiB.
- The C build step is accepted: the workspace already needs a C compiler for aws-lc-rs (ADR 0009). flate2 stays as a dev-dependency of `orewyn-net`: a test proves that another zlib reads orewyn's frames and that orewyn reads its frames.
- AES/CFB8 stays on the `aes` and `cfb8` crates. Encryption runs at 64 MiB/s on this machine with AES-NI, which is the floor: every byte needs one AES block that depends on the byte before it, about 36 cycles. Decryption could run eight blocks at once (measured 430 MiB/s with a hand-written loop), but a client sends too little for that to matter. `ponytail:` do it if a benchmark ever shows inbound decryption.

## Consequences

- Against the flate2 of before, compression costs 2.5 to 4.7 times less CPU and decompression 1.7 to 2.9 times less. Frames of the bench payload are within 1 % of the same size; real chunk frames are 1 % smaller.
- `orewyn-anvil` is not changed here: region chunks have no known inflated length and use gzip too, which fits a streaming zlib.
- Measured over loopback with a 12 kB chunk-like packet, 64 in a batch: 4.2 ms with one write for each frame, 3.3 ms queued with one flush, 0.29 ms when the frames were built once and queued with `queue_encoded`. The registry and tag packets of the configuration state use it: framed once at start, they take a login from 61 µs to 17 µs of CPU for each tick of `core:login-churn`. Chunks do not yet: the edge encodes and compresses each chunk for each player ([performance](../design/performance.md)).
- A packet of 256 to about 1,000 bytes still costs 7 to 11 µs to compress: resetting the match finder is the cost, as it is in zlib. A higher `compression-threshold` trades bytes for that time.
- A real chunk packet costs about 340 µs to compress at level 6, so a player at view distance 4 (81 chunks) costs 27 ms of compression while the edge compresses for each player. Level 4 takes 195 µs for 5 % more bytes; a `compression-level` key is not added here.
- A frame length reserves 4 KiB or as much as has arrived, whichever is more (it reserved the whole frame, up to 2 MiB for three bytes), and `Connection::set_frame_limit` lets a state with short packets refuse long frames by their length. The edge does not set it yet.
- libdeflate has no streaming API. Nothing in the protocol needs one: a frame is at most 2 MiB and a packet at most 8 MiB.

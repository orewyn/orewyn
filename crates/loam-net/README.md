# loam-net

Purpose: move frames of bytes between Loam and a client. TCP listener with connection limits, VarInt length framing, zlib compression above a threshold, and AES/CFB8 encryption.

Public API:

- `Listener`: accepts sockets, enforces the total and per-address limits.
- `Connection`: `read_frame`, `buffered_frame` (the next frame if it has arrived, without waiting), `write_frame`, `enable_compression`, `enable_encryption`. `queue_frame` and `queue_encoded` keep frames for one `flush`, so a batch is one write; `queue_encoded` takes a frame built once for many clients. `set_frame_limit` lowers the longest inbound frame for a state with short packets.
- `frame::encode`, `frame::encode_into`, `frame::decode`: framing as pure functions.
- `NetError`.

Must not depend on: `loam-protocol` packet types, `loam-edge`, `loam-auth`.

Since 0.0.5: `counters::snapshot()` gives packets and bytes in and out, per-thread counters summed on read. They count only with the `metrics` cargo feature ([ADR 0062](../../docs/adr/0062-metrics-feature-and-counting-allocator.md)).

Since 0.1.0: zlib through libdeflate with one compressor for each thread, and batched writes ([ADR 0150](../../docs/adr/0150-libdeflate-and-batched-writes.md)). `cargo bench -p loam-net` measures framing. `reference/DeflateBench.java` compresses chunk packets as the vanilla server does, for the comparison in the [performance design](../../docs/design/performance.md).

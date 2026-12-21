# loam-net

Purpose: move frames of bytes between Loam and a client. TCP listener with connection limits, VarInt length framing, zlib compression above a threshold, and AES/CFB8 encryption.

Public API:

- `Listener`: accepts sockets, enforces the total and per-address limits.
- `Connection`: `read_frame`, `write_frame`, `enable_compression`, `enable_encryption`.
- `NetError`.

Must not depend on: `loam-protocol` packet types, `loam-edge`, `loam-auth`.

Since 0.0.5: `counters::snapshot()` gives packets and bytes in and out, per-thread counters summed on read. They count only with the `metrics` cargo feature ([ADR 0062](../../docs/adr/0062-metrics-feature-and-counting-allocator.md)).

Compression reuses one zlib compressor for each core ([ADR 0128](../../docs/adr/0128-one-compressor-for-each-core.md)).

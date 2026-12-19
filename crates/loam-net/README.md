# loam-net

Purpose: move frames of bytes between Loam and a client. TCP listener with connection limits, VarInt length framing, zlib compression above a threshold, and AES/CFB8 encryption.

Public API:

- `Listener`: accepts sockets, enforces the total and per-address limits.
- `Connection`: `read_frame`, `write_frame`, `enable_compression`, `enable_encryption`.
- `NetError`.

Must not depend on: `loam-protocol` packet types, `loam-edge`, `loam-auth`.

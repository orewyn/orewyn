<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn::net

Purpose: move frames of bytes between orewyn and a client. TCP listener with connection limits, VarInt length framing, zlib compression above a threshold, and AES/CFB8 encryption.

Public API:

- `Listener`: accepts sockets and enforces the total and per-address limits. `accept` gives an `Incoming`, whose `open` gives the `Connection`. `behind` takes connections from load balancers only and reads the client's address from them.
- `proxy_protocol::parse`: the PROXY protocol header, versions 1 and 2, as a pure function ([ADR i0438](../../../../docs/adr/i0438-proxy-protocol-from-trusted-addresses.md)).
- `Connection`: `read_frame`, `buffered_frame` (the next frame if it has arrived, without waiting), `write_frame`, `enable_compression`, `enable_encryption`. `queue_frame` and `queue_encoded` keep frames for one `flush`, so a batch is one write; `queue_encoded` takes a frame built once for many clients. `set_frame_limit` lowers the longest inbound frame for a state with short packets.
- `frame::encode`, `frame::encode_into`, `frame::decode`: framing as pure functions.
- `NetError`.

Must not depend on: `orewyn::protocol` packet types, `orewyn::edge`. Only the module `auth` knows who a player is: no other module of this crate uses it, and it uses none of them (`cargo xtask check`, step "layering").

Since 0.0.5: `counters::snapshot()` gives packets and bytes in and out, per-thread counters summed on read. They count in every build ([ADR i1459](../../../../docs/adr/i1459-metrics-are-opentelemetry-instruments.md)).

Since 0.1.0: zlib through libdeflate with one compressor for each thread, and batched writes ([ADR 0150](../../../../docs/adr/0150-libdeflate-and-batched-writes.md)). `cargo bench -p orewyn` measures framing. `reference/DeflateBench.java` compresses chunk packets as the vanilla server does, for the comparison in the [performance design](../../../../docs/design/performance.md).

## `query`

Purpose: the datagrams of the vanilla Query protocol and its challenge tokens ([ADR 0700](../../../../docs/adr/0700-the-query-listener.md)). It holds no socket; the binary listens.

## `auth`

Purpose: authenticate a Java Edition player. Holds the login key exchange of 26.4 ([ADR 0018](../../../../docs/adr/0018-login-key-exchange.md)) and the Mojang session check, and returns a neutral profile.

Public API:

- `exchange::KeyPair::generate()` and `agree(side, own_name, peer, common)`: the X25519 exchange. The `Session` it returns gives `integrity_digest()`, `verify_integrity()`, `server_id()` and `stream_keys(side)`.
- `session::SessionService::new(discovery_url, timeout)` and `has_joined(name, server_id)`: `Ok(Some(Profile))` for a verified player, `Ok(None)` for a refused one, `Err` when the services are down. An answer is read up to 256 KiB, and a discovery document read over `https` cannot name an `http` endpoint ([security standards](../../../../docs/design/security.md)).
- `offline_uuid(name)`: the UUID vanilla uses in offline mode.

Tests check the exchange against vectors from vanilla's own classes.

Must not depend on: `orewyn::protocol`, `orewyn::edge`, or any Java packet type.

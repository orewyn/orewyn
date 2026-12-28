<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-net

Purpose: move frames of bytes between orewyn and a client. TCP listener with connection limits, VarInt length framing, zlib compression above a threshold, and AES/CFB8 encryption.

`orewyn` re-exports the crate as `orewyn::net`. The link between instances has its [own README](src/link/README.md).

Public API:

- `Listener`: accepts sockets and enforces the total and per-address limits. `accept` gives an `Incoming`, whose `open` gives the `Connection`. `behind` takes connections from load balancers only and reads the client's address from them.
- `proxy_protocol::parse`: the PROXY protocol header, versions 1 and 2, as a pure function ([ADR-0337](../../docs/adr/ADR-0337-proxy-protocol-from-trusted-addresses.md)).
- `Connection`: `read_frame`, `buffered_frame` (the next frame if it has arrived, without waiting), `write_frame`, `enable_compression`, `enable_encryption`. `queue_frame` and `queue_encoded` keep frames for one `flush`, so a batch is one write; `queue_encoded` takes a frame built once for many clients. `set_frame_limit` lowers the longest inbound frame for a state with short packets.
- `frame::encode`, `frame::encode_into`, `frame::decode`: framing as pure functions.
- `NetError`.
- `places::Places`: the places of a listener, limited in total and for each address. The listeners of the instance take theirs from it.

Must not depend on: `orewyn`, or any crate of the workspace but `orewyn-model` and `orewyn-telemetry`. Only the module `auth` knows who a player is: no other module of this crate uses it, and it uses none of them (`cargo xtask check`, step "layering").

`counters::snapshot()` gives packets and bytes in and out, per-thread counters summed on read. They count in every build ([ADR-0542](../../docs/adr/ADR-0542-metrics-are-opentelemetry-instruments.md)).

Zlib through libdeflate with one compressor for each thread, and batched writes ([ADR-0115](../../docs/adr/ADR-0115-libdeflate-and-batched-writes.md)). `cargo bench -p orewyn --bench compression` measures framing. The [performance design](../../docs/design/performance.md) compares it with the vanilla server.

## `query`

Purpose: the datagrams of the vanilla Query protocol and its challenge tokens ([ADR-0254](../../docs/adr/ADR-0254-the-query-listener.md)). It holds no socket; the binary listens.

## `auth`

Purpose: authenticate a Java Edition player. Holds the login key exchange of 26.4 ([ADR-0017](../../docs/adr/ADR-0017-login-key-exchange.md)), the Mojang session check, which returns a neutral profile, and the checks of signed chat ([ADR-2622](../../docs/adr/ADR-2622-signed-chat-is-relayed.md)).

Public API:

- `exchange::KeyPair::generate()` and `agree(side, own_name, peer, common)`: the X25519 exchange. The `Session` it returns gives `integrity_digest()`, `verify_integrity()`, `server_id()` and `stream_keys(side)`.
- `session::SessionService::new(discovery_url, timeout)` and `has_joined(name, server_id)`: `Ok(Some(Profile))` for a verified player, `Ok(None)` for a refused one, `Err` when the services are down. An answer is read up to 256 KiB, a discovery document read over `https` cannot name an `http` endpoint, no redirect is followed, and a bad discovery answer is not kept ([security standards](../../docs/design/security.md)).
- `session::ServiceKeys`: Mojang's public keys, from `SessionService::public_keys()`; `refresh(service)` keeps them current.
- `chat`: `signed_data`, `LastSeen` and `SignatureCache` for what a client saw and keeps; with the feature `instance`, `session_key_is_signed` and `Chain` check the signatures.
- `offline_uuid(name)`: the UUID vanilla uses in offline mode.

Tests check the exchange against vectors from vanilla's own classes.

Must not depend on: `orewyn::protocol`, `orewyn::edge`, or any Java packet type.

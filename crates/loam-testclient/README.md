# loam-testclient

Purpose: a Java Edition client on the generated codecs, in the client direction. Integration tests use it, and the 0.0.5 benchmark tool will build on it.

Public API:

- `TestClient::connect(addr)`, then `status()`, `login_offline(name)`, `login_online(...)`, `play_loop(...)`.
- Raw access (`send_raw`, `send_packet`, `recv_packet`) for bad-input tests.

Must not depend on: `loam-edge`, `loam-server`. It is the one crate outside `loam-protocol` and `loam-edge` that knows Java packet types ([ADR 0006](../../docs/adr/0006-one-protocol-variant-behind-the-edge.md)).

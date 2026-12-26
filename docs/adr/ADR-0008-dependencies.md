# ADR-0008. Keep dependencies few and well maintained

## Context

Every dependency is code to trust and to update.

## Decision

Take few, well-maintained dependencies. `cargo deny` checks licences and advisories. Each new dependency needs a reason in its commit message.

- HTTP client for the session check: reqwest with rustls and its default aws-lc-rs provider. It avoids OpenSSL, and ring is deprecated. It needs a C compiler, which the Rust toolchain needs anyway.
- Login crypto: x25519-dalek, hkdf, hmac, sha2 and getrandom ([ADR-0017](ADR-0017-login-key-exchange.md)); md-5 for offline player IDs.
- Packet compression: libdeflater ([ADR-0115](ADR-0115-libdeflate-and-batched-writes.md)).
- The data tool in `xtask`: ureq, a small blocking HTTP client.
- Shutdown: tokio-util's `CancellationToken`, and `TaskTracker` to wait for connection tasks.
- base64 for the favicon data URL.
- tempfile in the features `harness` and `witgen` only: a temporary file or folder that is created new, under a random name.
- tokio-tungstenite, with only its `handshake` feature, for the WebSocket of the management protocol ([ADR-0253](ADR-0253-the-management-protocol.md)).
- serde_json for JSON text and the status response.

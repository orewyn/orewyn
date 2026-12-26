# 0009. Dependencies

Status: accepted

## Context

Few, well-maintained dependencies. `cargo deny` checks licences and advisories.

## Decision

Use the crates suggested by the milestone prompt: tokio, bytes, thiserror, tracing, tracing-subscriber, serde, toml, uuid, flate2, aes with cfb8, rsa, sha1, proptest, criterion and cargo-fuzz. Use anyhow only in the binary and xtask. Changes from the suggestion are recorded below with their reason.

- HTTP client for the session check: reqwest with rustls (its default aws-lc-rs provider). reqwest is the most used async client on tokio; rustls avoids OpenSSL. rustls' ring provider is deprecated, so the default provider is kept. It needs a C compiler, which the Rust toolchain needs anyway on every target platform.
- Login crypto: x25519-dalek, hkdf, hmac, sha2 and getrandom instead of rsa and sha1, because 26.4 changed the login ([ADR 0018](0018-login-key-exchange.md)). md-5 for offline player IDs.
- flate2 rather than libdeflater: pure Rust (miniz_oxide backend), no C build step on Windows or macOS runners. Superseded for `orewyn-net` by [ADR 0150](0150-libdeflate-and-batched-writes.md): packet compression uses libdeflater.
- ureq in xtask only: a small blocking HTTP client for the data tool, which is not async code.
- tokio-util: `CancellationToken` for shutdown and `TaskTracker` to wait for connection tasks. Both are from the tokio project.
- base64 in orewyn only: the favicon data URL.
- tempfile in the features `harness` and `witgen` only: a temporary file or folder that is created new, under a random name. Already a dev-dependency.
- tokio-tungstenite in orewyn only: the WebSocket of the management protocol ([ADR 0697](0697-the-management-protocol.md)), with only its `handshake` feature.
- serde_json in orewyn-protocol, orewyn-edge and orewyn-testclient: JSON text and the status response.

## Consequences

Each new dependency needs a reason in its commit message.

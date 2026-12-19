# 0009. Dependencies

Status: accepted

## Context

Few, well-maintained dependencies. `cargo deny` checks licences and advisories.

## Decision

Use the crates suggested by the milestone prompt: tokio, bytes, thiserror, tracing, tracing-subscriber, serde, toml, uuid, flate2, aes with cfb8, rsa, sha1, proptest, criterion and cargo-fuzz. Use anyhow only in the binary and xtask. Changes from the suggestion are recorded below with their reason.

- HTTP client for the session server: chosen with the login step and recorded here.
- flate2 rather than libdeflater: pure Rust (miniz_oxide backend), no C build step on Windows or macOS runners.
- ureq in xtask only: a small blocking HTTP client for the data tool, which is not async code.
- tokio-util: `CancellationToken` for shutdown and `TaskTracker` to wait for connection tasks. Both are from the tokio project.
- base64 in loam-server only: the favicon data URL.
- serde_json in loam-protocol, loam-edge and loam-testclient: JSON text and the status response.

## Consequences

Each new dependency needs a reason in its commit message.

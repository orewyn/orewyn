# 0193. The link crate and its transport

Status: accepted

## Context

The proxy milestone links a proxy instance to game instances; the cluster services milestone and the failover milestone (proxy pair) link instances too. The design asks for TCP with mutual TLS.

## Decision

- A crate `orewyn-link` that knows no message meaning and depends on no other orewyn crate. A message is opaque bytes; its user defines the encoding.
- TCP, TLS 1.3 only, rustls with the aws-lc-rs provider that the session check already builds ([ADR 0009](0009-dependencies.md)). Both sides show a certificate of the cluster CA. Session resumption is off, so every link checks the certificates again.
- New dependencies: rustls, tokio-rustls and rustls-webpki (the TLS stack already in the tree), rcgen to make certificates, and time, which rcgen's validity dates need.
- Signed identity tokens and certificate making live in the same crate, apart from the edge, because both use the instance's key.

## Consequences

- The three later users share one transport and one set of limits.
- A link between instances costs TLS on both sides, also on one machine.

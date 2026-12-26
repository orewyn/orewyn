# ADR-0145. The link between instances is mutual TLS over TCP

## Context

A proxy links to game instances, and cluster services and proxy pairs link instances too.

## Decision

- `orewyn::net::link` knows no message meaning. A message is opaque bytes; its user defines the encoding.
- TCP, TLS 1.3 only, rustls with the aws-lc-rs provider ([ADR-0008](ADR-0008-dependencies.md)). Both sides show a certificate of the cluster CA. Session resumption is off, so every link checks the certificates again.
- Signed identity tokens and certificate making live in the same module, apart from the edge, because both use the instance's key.

## Consequences

All users share one transport and one set of limits. A link costs TLS on both sides, also on one machine.

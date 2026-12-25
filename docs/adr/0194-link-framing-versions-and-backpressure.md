# 0194. Link framing, versions, limits and backpressure

Status: accepted; the version rule is replaced by [ADR i1254](i1254-the-link-speaks-back-to-the-last-release.md)

## Context

Every length on the link needs a limit, a slow peer must not grow memory, and a cluster upgrades one instance at a time.

## Decision

- A frame is a big-endian `u32` length and that many bytes; length 0 is a keep-alive. The default limit is 8 MiB and the hard limit 16 MiB. A receiver reserves at most 64 KiB ahead of the bytes that arrived.
- After TLS, the dialer sends its current message version and the listener answers. Each side speaks its current version and the one before; the link uses the lower one. Versions two apart are refused. The handshake has its own format byte.
- Each direction has a queue bounded by count and by bytes. A full receive queue stops the reading, so TCP pushes back to the sender, whose queue fills. `send` waits; `try_send` reports `Full`.
- The handshake, each write and the peer's silence have timeouts. A listener bounds the handshakes in progress and the open links.

## Consequences

- A user of the link bumps its version with every change to its messages and keeps the previous encoding until the next one.
- A consumer that stops taking messages ends the link after the peer's write timeout.
- A connection without a certificate holds one of the handshake slots until the handshake timeout. The link port belongs on a private network.

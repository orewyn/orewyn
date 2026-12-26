# ADR-0146. Link framing, limits and backpressure

## Context

Every length on the link needs a limit, and a slow peer must not grow memory.

## Decision

- A frame is a big-endian `u32` length and that many bytes; length 0 is a keep-alive. The default limit is 8 MiB and the hard limit 16 MiB. A receiver reserves at most 64 KiB ahead of the bytes that arrived.
- After TLS, a handshake with its own format byte settles the message version ([ADR-0498](ADR-0498-the-link-speaks-back-to-the-last-release.md)).
- Each direction has a queue bounded by count and by bytes. A full receive queue stops the reading, so TCP pushes back to the sender, whose queue fills. `send` waits; `try_send` reports `Full`.
- The handshake, each write and the peer's silence have timeouts. A listener bounds the handshakes in progress and the open links.

## Consequences

A consumer that stops taking messages ends the link after the peer's write timeout. A connection without a certificate holds a handshake slot until the handshake timeout. The link port belongs on a private network.

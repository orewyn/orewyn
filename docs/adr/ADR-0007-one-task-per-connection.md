# ADR-0007. Run one tokio task for each connection

## Context

A failure in one connection must never affect another, waits need timeouts and shutdown must reach every connection.

## Decision

Use tokio. Each accepted connection runs in its own task, which owns its socket, reads and writes directly, and selects on the socket, its timers and a shared shutdown signal. There is no global mutable state; shared read-only state is passed in an `Arc`.

## Consequences

A panic or error ends one task only. A slow client stalls its own task until a write timeout disconnects it.

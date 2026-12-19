# 0008. One async task per connection on tokio

Status: accepted

## Context

Each connection must be isolated: a failure in one must never affect another. Waits need timeouts and shutdown must reach every connection.

## Decision

Use tokio. Each accepted connection runs in its own task. The task owns its socket, reads and writes directly, and selects on the socket, its timers and a shared shutdown signal. There is no global mutable state; shared read-only state is passed in an `Arc`.

## Consequences

A panic or error ends one task only. Backpressure is natural: a slow client stalls its own task until a write timeout disconnects it.

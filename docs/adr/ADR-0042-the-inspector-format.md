# ADR-0042. Write the inspector as JSON lines

## Context

An admin must see why each decision won or lost.

## Decision

The host keeps the records in a bounded in-memory ring. With `events.inspector.enabled`, a background thread appends them to `events.inspector.path` as JSON lines with a `v` field (version 1). The tick never waits for the writer. When the ring is full, the oldest records are dropped and the next line carries the count.

## Consequences

Dropped records are visible, not silent.

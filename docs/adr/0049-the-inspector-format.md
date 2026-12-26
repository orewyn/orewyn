# 0049. The inspector format

Status: accepted

## Context

An admin must see why each decision won or lost. The benchmark tool milestone will compare a replay with the original run decision by decision.

## Decision

The host keeps the records in a bounded in-memory ring. With `events.inspector.enabled`, a background thread appends them to `events.inspector.path` as JSON lines with a `v` field (version 1). The tick never waits for the writer. When the ring is full, the oldest records are dropped and the next line carries the count. The format is in `docs/reference/events.md`.

## Consequences

The file is for people and for replay tests. Dropped records are visible, not silent.

# ADR-0062. Save plugin state periodically for trap recovery

## Context

A trapped copy would otherwise start with empty memory.

## Decision

- Every `plugin-reload.save-interval-ticks` ticks (default 100), at a tick boundary, the host calls `save` on each copy that exports `orewyn:lifecycle/state` and keeps the last good result. A failed save, or one over `plugin-reload.state-max-mib`, logs and keeps the previous one.
- After a trap the new copy gets `restore` with the last good save and its plugin version. A restore that fails or traps counts toward `traps-before-disable`, and the copy starts empty.
- Saves run in plugin-ID order on the tick thread and are kept in memory only.

## Consequences

A trap loses up to `save-interval-ticks` ticks of state.

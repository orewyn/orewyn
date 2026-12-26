# 0079. Periodic saves give a trapped copy its memory back

Status: accepted

## Context

The instance plugins milestone starts a trapped copy with empty memory. With a save hook the host can do better. The owner settled the freshness on 2026-12-20: save every 100 ticks (`plugin-reload.save-interval-ticks`) and restore the last good save.

## Decision

- Every `save-interval-ticks` ticks, at a tick boundary, the host calls `save` on each copy that exports `orewyn:lifecycle/state` and keeps the last good result with the copy. A failed or oversized save (`state-max-mib`) logs and keeps the previous one.
- After a trap the host makes a new copy and calls its `restore` with the last good save and the saved copy's plugin version. A restore that fails or traps counts as one more trap toward `traps-before-disable`, and the new copy starts empty.
- Copies are saved in plugin-ID order on the tick thread. `ponytail:` move the saves to a pool job if the benchmark shows a cost.
- The save is kept in memory only ([ADR 0076](0076-the-reload-trigger-and-reload-sets.md)): disk comes with world saves in the overworld milestone on the same entries.

## Consequences

A trap loses up to `save-interval-ticks` ticks of state, not all of it. The state of a plugin that is saved and then reloaded is the fresh one from the reload's own save, not the periodic one.

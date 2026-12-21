# 0128. The minimal block write path

Status: accepted

## Context

A template test needs a change that one copy sees and another does not. Block placing with updates arrives in 0.2.1.

## Decision

- The host contract `host:blocks/write` has `set(world, positions, states)` with the permission `host:blocks/write`. The batch is queued and applied at the end of the tick, in sender order.
- A write loads the template chunk when it has to. A write to another chunk that is not loaded is dropped with a warning: a write never generates a chunk.
- A write updates the heightmaps. `ponytail:` no block updates, light updates or neighbour reactions. Upgrade path: 0.2.1.
- `ponytail:` clients that have the chunk are sent the whole chunk again. Upgrade path: section block updates in 0.2.1.

## Consequences

Minigame plugins can build and reset arenas now. A small write costs a whole chunk packet for each viewer, and light stays as it was, until 0.2.1.

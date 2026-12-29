# ADR-2573. A plugin runs a spawner with calls of the block hook

## Context

Spawners belong to plugins (`docs/design/core.md`). A plugin claims their tick with `block-entity-tick`, but it could only spawn mobs that it owns. A spawner draws its next delay only when a mob appeared, so the plugin needs the answer at once.

## Decision

`host:blocks/level` gets `spawn-natural` and `count-entities`. The entities of the instance are lent to the call with its chunks. A spawn is checked by the spawner rules of the core at once and answered. The mob appears when the call is over, and belongs to the instance. `"vanilla:spawners" = false` turns off the spawners of the core alone.

## Consequences

- A mob is spawned only from a hook of a claimed block, not from a tick handler of a plugin.
- A spawn answered `true` is not seen by the reads of `ctx` until the next tick. `count-entities` of the same call counts it.
- The core keeps its own spawner until the plugin passes the same recordings.

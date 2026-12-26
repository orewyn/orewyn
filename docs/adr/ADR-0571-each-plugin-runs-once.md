# ADR-0571. Each plugin runs once per instance

## Context

Plugins scoped to a world or region make every plugin author reason about copies, and the instance already runs different plugins in parallel.

## Decision

Each plugin runs once on an instance. There is no scope, message bus between copies or merge and split hook. A config or manifest with `scope`, the preset, `plugin-limits.max-copies`, the bus limits, `tick.max-call-rounds`, the manifest table `[scaling]` or the contracts `host:bus/send` and `host:scope/region-hooks` is refused with a message that says to delete it. Generator and job copies stay.

## Consequences

A plugin keeps plain state in memory, in a map keyed by world when it belongs to one. One plugin's work for all its worlds runs on one core. The memory limit and the call deadline are for all its worlds together.

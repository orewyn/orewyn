# i1582. Each plugin runs once per instance

Status: accepted; "`worlds = [...]` stays" is replaced by [ADR i1707](i1707-plugins-run-on-the-whole-instance.md)

## Context

A plugin could run at instance, world or region scope. Scopes made every plugin author reason about copies: a message bus between them, merge and split hooks, routed contract calls, a handle that another region refuses, and a scope comparison in the test harness. The instance already runs different plugins in parallel.

## Decision

Each plugin runs once on an instance. The config key `scope`, the preset, `plugin-limits.max-copies` and the bus limits, `tick.max-call-rounds`, the manifest table `[scaling]` and the contracts `host:bus/send` and `host:scope/region-hooks` are gone. A config or manifest that still has one is refused with a message that says to delete it. `worlds = [...]` stays. Generator and job copies stay.

This replaces ADRs 0038, 0040, 0065 (the parts about copies), 0068 and 0069, 0072 (the parts about copies), 0074, 0075, 0078, 0091 and 0351 where they are about copies.

## Consequences

The SDK and the host are smaller, and a plugin keeps plain state in memory: a map keyed by world when it belongs to one. One plugin's work for all its worlds runs on one core. The memory limit and the call deadline are for all its worlds together.

# ADR-0380. Facts about the running instance

## Context

Plugins need the tick time, versions, player limit and running plugins. The tick time differs on every run, and a replay must give the same outputs.

## Decision

- `host:instance/read` ([ADR-0242](ADR-0242-plugins-read-whether-the-instance-is-offline.md)) has `orewyn-version`, `minecraft-version`, `tick-time-micros`, `max-players` and `plugins`, under its one permission.
- The kernel writes the changing facts before a tick runs its plugins, so they are stable within a tick and decide may read them.
- The tick time is the average of the last 100 ticks, as vanilla's. Each tick record holds it, and a replay takes it from there.
- The tick rate is not a host function: the SDK derives it from the tick time.
- `plugins` is text with one ID on each line.

## Consequences

A plugin can do less when the tick is late.

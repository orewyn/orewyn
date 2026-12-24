# i0536. Facts about the running instance

Status: accepted

## Context

Plugins need the tick time, the versions, the player limit and the plugins that run. `host:instance/read` held only facts that never change while the instance runs ([ADR 0672](0672-plugins-read-whether-the-instance-is-offline.md)). The tick time differs on every run, and a replay must give the same outputs.

## Decision

- The same contract and permission gain `orewyn-version`, `minecraft-version`, `tick-time-micros`, `max-players` and `plugins`.
- The kernel writes the changing facts before a tick runs its plugins, so they are stable within a tick and decide may read them.
- The tick time is the average of the last 100 ticks, as vanilla's. Each tick record holds it, and a replay takes it from there, as it takes the number of chunk jobs.
- The tick rate is not a host function: the SDK derives it from the tick time.
- `plugins` is text with one ID on each line, as `host:registry` gives a tag.

## Consequences

A plugin can do less when the tick is late. A recording made before this change replays with a tick time of 0.

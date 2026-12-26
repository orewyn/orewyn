# ADR-0366. The edge holds what one player sees of time, weather and border

## Context

A plugin shows one player a time, weather or world border of their own, which the kernel's updates of the world's would overwrite.

## Decision

- `host:display/write` has `player-time`, `player-weather`, `player-border` and a `reset-` for each. They are display only, so the kernel's clocks, borders and movement checks do not change.
- The edge holds the overrides of each client, next to the last time and border of the world. It puts the override in place of what the kernel sends, and a reset sends the world's again without asking the kernel.
- An override lasts until the plugin resets it or the player leaves the instance, also in other worlds; after a change of world the edge sends it again. Among plugins the last call wins.
- A time either stands still or moves with the world's clock, ahead of it by the difference modulo the eight days of the moon's cycle.
- The world's weather ([ADR-0288](ADR-0288-the-kernel-ticks-the-weather.md)) goes through the same place.

## Consequences

The client stops at the border it was told, although the instance holds nobody to it. An override stays when its plugin unloads, as the sidebar does ([ADR-0094](ADR-0094-host-display.md)).

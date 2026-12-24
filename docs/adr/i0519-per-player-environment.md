# i0519. The edge holds what one player sees of time, weather and border

Status: accepted

## Context

A plugin shows one player a time of day, a weather or a world border of their own ([#519](https://github.com/orewyn/orewyn/issues/519)). The kernel keeps sending the world's time every second and its border on each change, which would overwrite them.

## Decision

- Six functions in `host:display/write`: `player-time`, `player-weather`, `player-border` and a `reset-` for each. They are display only, so the kernel's clocks, borders and movement checks do not change.
- The edge holds the overrides of each client, next to the last time and border of the world. It puts the override in place of what the kernel sends, and a reset sends the world's again without asking the kernel.
- An override lasts until the plugin resets it or the player leaves the instance, also in other worlds; after a change of world the edge sends it again. Among plugins the last call wins.
- A time either stands still or moves with the world's clock, ahead of it by the difference modulo the eight days of the moon's cycle.
- The world's weather ([ADR i0256](i0256-the-kernel-ticks-the-weather.md)) goes through the same place, so an override holds while the world's changes and a reset shows what the world has by then.

## Consequences

The kernel and replays need to know nothing more. The client stops at the border it was told, although the server holds nobody to it. An override stays when its plugin unloads, as the sidebar does ([ADR 0118](0118-host-display.md)).

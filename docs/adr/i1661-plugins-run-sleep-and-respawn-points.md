# i1661. Plugins run sleep and respawn points

Status: accepted

## Context

`fallow` is to hold the day, the weather and sleeping ([ADR i1525](i1525-orewyn-is-only-the-core.md)). A plugin could not: one switch, `vanilla:daylight`, stopped the day and made beds do nothing, and no plugin could put a player to bed or name its respawn point.

## Decision

- Beds get their own part, `vanilla:sleep`. `vanilla:daylight` keeps the day cycle and the weather that changes by itself.
- With `vanilla:sleep` off, a click on a bed does nothing, nobody counts the sleepers and daylight wakes nobody. What any sleeper needs stays: it gets up when hurt, moved, when its bed breaks or when its client asks.
- `host:players/change` gets `sleep`, `wake`, `set-respawn-point` and `clear-respawn-point`; `host:players/state` gets `bed` and `respawn-point`. `sleep` asks only that there is a free bed: the plugin decides the rest.
- What a plugin does raises none of `orewyn:player/sleep`, `wake` and `respawn-point`, so the plugin that runs sleep never asks itself.
- `host:worlds/read` gets `dimension` and `clock`.

## Consequences

- A plugin runs sleep with the native part off, or adds to it with the part on.
- A config that turned `vanilla:daylight` off to stop beds also turns `vanilla:sleep` off.
- Other plugins that watch `orewyn:player/sleep` do not hear of a sleeper that a plugin put to bed.

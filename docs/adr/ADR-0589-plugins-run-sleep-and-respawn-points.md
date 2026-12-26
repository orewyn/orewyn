# ADR-0589. Plugins run sleep and respawn points

## Context

A plugin that holds the day, the weather and sleeping ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)) has to turn off beds apart from the day cycle, put a player to bed and name its respawn point.

## Decision

- Beds have their own part, `vanilla:sleep` ([ADR-0555](ADR-0555-each-part-of-survival-has-a-switch.md)). `vanilla:daylight` is the day cycle and the weather that changes by itself.
- With `vanilla:sleep` off, a click on a bed does nothing, nobody counts the sleepers and daylight wakes nobody. A sleeper still gets up when hurt, moved, when its bed breaks or when its client asks.
- `host:players/change` has `sleep`, `wake`, `set-respawn-point` and `clear-respawn-point`; `host:players/state` has `bed` and `respawn-point`. `sleep` asks only that there is a free bed: the plugin decides the rest.
- What a plugin does raises none of `orewyn:player/sleep`, `wake` and `respawn-point`, so the plugin that runs sleep never asks itself.
- `host:worlds/read` has `dimension` and `clock`.

## Consequences

Other plugins that watch `orewyn:player/sleep` do not hear of a sleeper that a plugin put to bed.

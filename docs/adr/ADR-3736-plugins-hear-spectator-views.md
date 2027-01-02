# ADR-3736. Plugins hear when a spectator's view begins and ends

## Context

A plugin that runs a kill cam or a replay view must know when the spectator's view ends, and why, to start it again or to clean up. Nothing told of it ([ADR-0323](ADR-0323-spectator-camera.md)).

## Decision

- `orewyn:player/spectate-start` and `orewyn:player/spectate-end` are player changes that have happened ([ADR-0360](ADR-0360-player-change-events.md)), so no plugin can cancel them.
- The end names the target and one reason: `sneak`, `teleport`, `game-mode`, `target-left`, `stopped` (a command or a plugin gave the view back) or `switched` (another target follows).
- A new view through the same target raises nothing. A player that leaves the instance raises only `orewyn:player/leave`.
- `host:clients/read` `spectating` reads what a player views through, as of the start of the tick.

## Consequences

A plugin that wants to hold a view starts it again after the end, so the spectator sees its own view for a tick. An event that can refuse the end would need a new decision.

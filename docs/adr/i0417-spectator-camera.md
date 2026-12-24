# i0417. A spectator's camera lives in the kernel

Status: accepted

## Context

A spectator can view through an entity. The client only sets the view: the instance has to move the player with the target, so that the chunks and entities around the target reach the client. A client also ignores a camera on an entity that it has not been shown.

## Decision

- The kernel keeps one camera for each spectator that views through an entity, with the target's UUID. Each tick it puts the spectator at the target, before chunks are streamed, and ignores the client's own moves.
- `set_camera` is sent by tracking, in the tick in which the client has been shown the target, and again if the target leaves view or becomes a new entity. So `/spectate` works across any distance and across worlds.
- A spectator that views through an entity is shown to nobody, as in vanilla.
- A spectator stays a spectator when `/spectate` or the spectator menu takes it to a world with another `game-mode`, unlike `/tp`, as in vanilla.
- The two packets raise no plugin event.

## Consequences

The view survives region borders without any handover. A target that goes to another world ends the view, where vanilla leaves the spectator behind at the target's coordinates. Falling blocks cannot be targets. Every target is clicked as if it had the box of a player.

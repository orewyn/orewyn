# 0070. Positions place players in regions and are not validated

Status: superseded by [0171](0199-movement-validation-behind-the-movement-event.md)

## Context

Regions need a position for each player. The parallel regions milestone has no movement rules: players are spectators in a void ([ADR 0020](0020-join-as-spectator-in-the-void.md)). Validating positions needs the movement rules of the worlds milestones.

## Decision

- The edge turns the three move packets (position, position and rotation, rotation) into `PlayerMoved { uuid, position, rotation }` and sends it through a bounded channel to the kernel (capacity four times the presence capacity). A full channel drops the move and logs it; the next move replaces it.
- The edge does not know sections. It rejects a packet with a non-finite coordinate. The kernel keeps the last position of each tick (last wins) and writes it to the host component `host:player/position` (world handle, x, y, z, yaw, pitch: 40 bytes).
- No bound, speed or collision check is made. A client can place itself anywhere, and thus open a region anywhere.
- The recording keeps `Input::Moved`, so a replay moves players as the live run did.

## Consequences

An abusive client can open regions with teleports, up to the player limit of the instance (a player holds at most one footprint). The worlds milestones replace this with movement rules. Until then, `plugin-limits.max-copies` caps copies and refuses new region copies over the cap with a log line.

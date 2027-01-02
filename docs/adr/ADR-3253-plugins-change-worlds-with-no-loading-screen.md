# ADR-3253. A plugin can change a player's world with no loading screen

## Context

A world change sends `respawn` ([ADR-0032](ADR-0032-respawn-sequence-for-a-world-change.md)), which always shows the loading screen. [ADR-3215](ADR-3215-seamless-switches.md) spares the screen on a move between instances by keeping the client in its level. A move between the worlds of one instance can do the same.

## Decision

- **A call of its own.** `host:worlds/manage` gets `move-player-seamlessly`, with a position. `move-player` and `move-player-to` show the screen as before.
- **No respawn.** The edge removes the entities and chunks of the old world and its rain, resets the camera and points compasses at the new spawn point. The kernel then sends what it sends on any world change, and the teleport.
- **The dimension type decides.** To a world of another type the client gets `respawn`: only that packet changes its sky and height.

## Consequences

- The client keeps the dimension name of the level it loaded. What compares a world name with it, such as a lodestone compass or a death location, means that level until the next `respawn`.
- The teleport stops the player's motion.
- `ponytail:` a position near where the client is could move it by nothing, as on a switch between instances ([ADR-3215](ADR-3215-seamless-switches.md)).
- Menus and dialogs of plugins stay open, as the client gets no packet that closes them.

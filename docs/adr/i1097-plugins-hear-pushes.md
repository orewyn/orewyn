# i1097. Plugins hear the pushes of players

Status: accepted

## Context

A client moves its own player, so a velocity that the server gives it explains moves that nothing else does. A plugin that predicts movement, such as a movement check, could not know of knockback, explosions, a mace smash, the pull of a fishing rod or another plugin's launch.

## Decision

- One event, `orewyn:player/push`, in the `change` case of the plugin body ([ADR i0513](i0513-player-change-events.md)), with `velocity` in blocks per tick and `adds`: whether the client adds it to its own velocity or takes it instead. It has no field, so plugins only react.
- The kernel raises it where every command to a client passes (`send_command`), from the command that carries the velocity. A new push that sends such a command is heard without more code. The pull of a fishing rod is the exception: the client works it out from an entity status, so reeling in a player raises it.
- It is raised at the start of the next tick, before the events of what clients did, so a plugin hears it before any move that it can explain.
- Nothing is raised while no plugin watches.

## Consequences

- The world-plugin event body has a new case, so plugins must be built again.
- The velocity is the kernel's; the client gets it rounded by the packet, and the pull of a fishing rod is computed from the client's own view of the bobber.
- What a client does by itself, such as a firework boost, a riptide, water or a slime block, is no push.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. Only the server raises a push, one for each velocity that it sends.

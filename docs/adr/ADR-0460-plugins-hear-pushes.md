# ADR-0460. Plugins hear the pushes of players

## Context

A client moves its own player, so a velocity from the instance explains moves that nothing else does. A movement check must know of knockback, explosions, a mace smash, a fishing rod or a plugin's launch.

## Decision

- One event, `orewyn:player/push`, in the `change` case of the plugin body ([ADR-0360](ADR-0360-player-change-events.md)), with `velocity` in blocks per tick and `adds`: whether the client adds it to its own velocity or takes it instead. It has no field, so plugins only react.
- The kernel raises it where every command to a client passes (`send_command`), from the command that carries the velocity. Reeling in a player with a fishing rod raises it too, although the client works that pull out from an entity status.
- It is raised at the start of the next tick, before the events of what clients did, so a plugin hears it before any move that it explains.
- Nothing is raised while no plugin watches.

## Consequences

- The velocity is the kernel's; the client gets it rounded, and computes a fishing rod's pull from its own view of the bobber.
- What a client does by itself, such as a firework boost, a riptide, water or a slime block, is no push.

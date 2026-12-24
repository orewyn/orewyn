# i0513. Events for what players change

Status: accepted

## Context

A plugin could only poll `ctx.stance` every tick to see a player start to sneak or fly, and could not stop a teleport, a hand swap or a game mode change.

## Decision

- Nine events in `orewyn:player`. `toggle-sneak`, `toggle-sprint`, `jump` and `settings` have no field: the client did it and only says so. `toggle-glide`, `toggle-flight`, `swap-hands`, `teleport` and `game-mode` have `cancel` alone.
- One plugin body case, `change`, carries what is not a client action; `swap-hands` is a client action, so it keeps its place in the order of the client's packets (`seq`).
- As for sleep ([ADR i0737](i0737-plugins-decide-sleep.md)), what no plugin watches happens at once. What one watches and can refuse is held until its event is applied in the next tick. A refused flight or glide sends the client its true abilities or stance again, and a refused swap its inventory.
- A jump is what vanilla counts as one: a move that leaves the ground upwards, by a player who does not fly, glide or swim.
- `teleport` is raised for the `teleport` command, a plugin, an ender pearl and a spectator's teleport menu. A movement setback, a respawn, a saved position at a join, getting out of a bed and a portal (`orewyn:player/portal`) raise none. A move that only names a world raises none.
- `game-mode` is raised for the `gamemode` command, a plugin and the game mode of an entered world. A saved game mode at a join and the spectator mode of a hardcore death raise none.
- A change of world drops the teleports that still wait and the game mode that the left world asked for. Abilities that a plugin sets while a game mode waits follow it.
- A `toggle-glide` with `gliding` false says that a glide ended at a landing. A cancel does nothing to it.

## Consequences

- With a plugin on a refusable event, what it decides happens one tick later than in vanilla. The `teleport` and `gamemode` commands answer before the event is decided.
- While a plugin watches `teleport`, a plugin's own setback waits too. Cancel `orewyn:player/move` to refuse a move in the same tick.
- While a plugin watches `swap-hands`, a drop key pressed in the same tick as the swap acts first.
- The world-plugin event body has a new case, so plugins must be built again.
- A cancelled ender pearl teleport also spares the thrower its damage.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. A change waits for one tick, and a client adds at most one per packet, so the packet rate limit bounds what waits.

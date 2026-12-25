# i0960. Plugins decide death and respawn

Status: accepted

## Context

[ADR i0200](i0200-death-and-respawn.md) put death and respawn in the kernel, where plugins hear nothing of them. A minigame needs to keep a player alive, keep its inventory or send it to a lobby.

## Decision

- `orewyn:player/death` is raised when a player has no health left, with the damage type and the player who dealt the last blow. `cancel` leaves the player alive with full health. `keep-inventory`, 0 or 1, starts as the world's `keep_inventory` game rule.
- `orewyn:player/respawn` is raised when the client of a dead player asks to come back. `to` starts as the world it would come back in; another world means that world's spawn point, without a bed or an anchor. `cancel` sends a new death screen, because the client disables the button that it pressed.
- As for portals ([ADR 0674](0674-plugins-decide-portal-travel.md)), what no plugin watches happens at once, and what one watches is decided at the start of the next tick. Until then a player with no health does and takes nothing, and is not told that its health is gone, so no death screen opens for a death that is cancelled.
- A player who leaves before its death is decided dies, so that leaving saves no inventory that the death would drop.
- A player who joins dead raises the respawn event too ([ADR i0904](../adr/i0904-a-player-who-leaves-dead-respawns-at-the-join.md)); a cancel shows it the death screen.
- A move by a plugin or a command takes a dead player along without asking: it says where the player goes.

## Alternatives

- A field for the health after a cancel: rejected for now. Full health is what the kernel gave before death was built; a plugin that wants less sets it from a timer.
- A field for the respawn position: rejected. A plugin that wants one moves the player in a react handler.
- A field for the death message: left out. The `show_death_messages` game rule and the plugin's own messages cover it.

## Consequences

- With a plugin on an event, what it decides happens one tick later than in vanilla.
- The world-plugin body has two new cases, so a plugin built before this change must be built again.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. At most one death and one respawn wait for each player.

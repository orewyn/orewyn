# ADR-0436. Plugins decide death and respawn

## Context

Death and respawn are in the kernel ([ADR-0270](ADR-0270-death-and-respawn.md)). A minigame must keep a player alive, keep their inventory or send them to a lobby.

## Decision

- `orewyn:player/death` is raised when a player has no health left, with the damage type and the player who dealt the last blow. `cancel` leaves the player alive with full health. `keep-inventory`, 0 or 1, starts as the world's `keep_inventory` game rule.
- `orewyn:player/respawn` is raised when the client of a dead player asks to come back. `to` starts as the world they would come back in; another world means that world's spawn point, without a bed or anchor. `cancel` sends a new death screen, because the client disables the button that it pressed.
- As for portals ([ADR-0244](ADR-0244-plugins-decide-portal-travel.md)), what no plugin watches happens at once, and what one watches is decided at the start of the next tick. Until then a player with no health does and takes nothing and is not told that their health is gone.
- A player who leaves before their death is decided dies, so that leaving saves no inventory that the death would drop.
- A player who joins dead raises the respawn event too ([ADR-0432](ADR-0432-a-player-who-leaves-dead-respawns-at-the-join.md)); a cancel shows the death screen.
- A move by a plugin or command takes a dead player along without asking.
- There are no fields for health after a cancel, respawn position or death message: a plugin sets health from a timer and moves the player in a react handler.

## Consequences

- A watched death or respawn happens one tick later than in vanilla.
- At most one death and one respawn wait for each player.

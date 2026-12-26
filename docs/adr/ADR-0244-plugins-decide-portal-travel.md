# ADR-0244. Plugins decide each travel through a portal

## Context

A lobby or a minigame needs to stop a portal travel or to send the player elsewhere.

## Decision

- The kernel raises `orewyn:player/portal` when a player in a Nether or end portal is ready to travel and the portal's world has a linked world. The event belongs to the world that the player leaves.
- `cancel` keeps the player where it is. `to` is a world ID that starts as the linked world; `set` and `override` change it. Its apply check is `world`: a target with no chunks is dropped, and if no other decision is left the travel is refused. There is no fallback to the linked world, which would send a redirected player somewhere else by mistake.
- The way through follows the portal, not the target's name. A Nether portal scales the position by the two dimensions and finds or builds a portal in the target. An end portal leads to the obsidian platform of a target that is an End, and to the spawn point of any other.
- A travel that no plugin watches starts at once; a watched one is decided at the start of the next tick.

## Consequences

- With a plugin on the event, a travel starts one tick later than in vanilla.
- A cancelled travel is asked again only after the player leaves the portal and returns, because the portal cooldown already runs.
- At most one travel waits for each player. The target is checked against the loaded worlds, and subscribing needs the permission that every event needs.

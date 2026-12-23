# 0674. Plugins decide each travel through a portal

Status: accepted

## Context

[ADR 0622](0622-portals-travel-in-the-kernel.md) built portals in the kernel, and a plugin could not stop a travel or send the player elsewhere. A lobby or a minigame needs both.

## Decision

- The kernel raises `orewyn:player/portal` when a player in a Nether or end portal is ready to travel and the portal's world has a linked world. The event belongs to the world that the player leaves, and to its region.
- `cancel` keeps the player where it is. `to` is a world ID, starting as the linked world; `set` and `override` change it. Its apply check is `world`: a target with no chunks is dropped, and if no other decision is left the travel is refused.
- The way through follows the portal, not the target's name. A Nether portal scales the position by the two dimensions and finds or builds a portal in the target. An end portal leads to the obsidian platform of a target that is an End, and to the spawn point of any other.
- As for block changes ([ADR 0510](0510-block-events-and-fluid-ticks.md)), a travel that no plugin watches starts at once, and a watched one is decided at the start of the next tick.

## Alternatives

- A separate flag for "send to spawn" instead of a portal: rejected. A plugin that wants that cancels and calls `move_player`.
- Raising the event for portals with no linked world, so that a plugin can give them one: rejected. Nobody is about to travel; the world links of the config do that.
- Falling back to the linked world when the target does not exist: rejected. A plugin that redirects a player must not send it somewhere else by mistake, and the merge pipeline refuses an event whose decisions all fail.

## Consequences

- With a plugin on the event, a travel starts one tick later than in vanilla.
- A cancelled travel is asked again only after the player leaves the portal and returns, because the portal cooldown already runs.
- The event's world-plugin body is new, so a plugin built before this change must be built again.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. At most one travel waits for each player. The target is a world ID checked against the loaded worlds; the permission to subscribe is the one every event needs.

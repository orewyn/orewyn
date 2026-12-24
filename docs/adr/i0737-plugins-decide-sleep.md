# i0737. Plugins decide sleeping and respawn points

Status: accepted

## Context

[ADR i0257](i0257-sleep-beds-and-respawn-points.md) put beds and respawn anchors in the kernel. Plugins could neither see nor stop them, which a lobby or a minigame needs.

## Decision

- Three events in `orewyn:player`, each with `cancel` alone: `sleep` before a player lies down, `respawn-point` before a player gets another respawn point at a bed or an anchor, and `wake` when a player gets up.
- As for portals ([ADR 0674](0674-plugins-decide-portal-travel.md)), what no plugin watches happens at once, and what one watches is decided at the start of the next tick. `sleep` and `respawn-point` check again that it can still be done.
- A `wake` is refused only when the player asked to get up. For the other reasons (`day`, `hurt`, `moved`, `bed-gone`) the player is up already, and the kernel ignores a cancel: react handlers still run. A sleeper who could not stay would otherwise be asked again every tick.
- A player who leaves the instance raises no `wake`; `orewyn:world/player-left` says it.
- While a plugin watches `orewyn:block/spread`, each flame of a bed's or an anchor's explosion is such an event, so that what protects a claim from fire protects it from this too.

## Consequences

- With a plugin on an event, what it decides happens one tick later than in vanilla.
- The world-plugin body has three new cases, so a plugin built before this change must be built again.
- While a plugin watches `orewyn:block/explode`, the blocks go a tick later and only what was air already catches fire.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener, queue or config key. At most one request of each kind and block waits for each player, for one tick.

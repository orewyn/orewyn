# ADR-0419. Plugins decide sleeping and respawn points

## Context

Beds and respawn anchors are in the kernel ([ADR-0289](ADR-0289-sleep-beds-and-respawn-points.md)), and a lobby or minigame must see and stop them.

## Decision

- Three events in `orewyn:player`, each with `cancel` alone: `sleep` before a player lies down, `respawn-point` before a player gets another respawn point at a bed or anchor, and `wake` when a player gets up.
- As for portals ([ADR-0244](ADR-0244-plugins-decide-portal-travel.md)), what no plugin watches happens at once, and what one watches is decided at the start of the next tick. `sleep` and `respawn-point` check again that it can still be done.
- A `wake` is refused only when the player asked to get up. For `day`, `hurt`, `moved` and `bed-gone` the player is up already: the kernel ignores a cancel, and react handlers still run.
- A player who leaves the instance raises no `wake`; `orewyn:world/player-left` says it.
- While a plugin watches `orewyn:block/spread`, each flame of a bed's or anchor's explosion is such an event.

## Consequences

- A watched act happens one tick later than in vanilla.
- While a plugin watches `orewyn:block/explode`, the blocks go a tick later and only what was air already catches fire.
- At most one request of each kind and block waits for each player, for one tick.

# ADR-0690. What plugins make of the core's things belongs to the core

## Context

TNT priming, droppers, dispensers and detector rails stay in orewyn because a plugin cannot make primed TNT, loose items, projectiles, falling blocks or minecarts, or reach the ones that lie in a world (#1690). `host:entities/write.spawn` makes an entity that is only seen.

## Decision

`host:entities/write` gets `spawn-item`, `spawn-projectile`, `spawn-minecart`, `take-item`, `move-item-into` and `push-cart`, and `read` gets `items` and `carts`. Primed TNT and falling blocks change blocks, so `spawn-tnt` and `spawn-falling-block` belong to `host:blocks/write`. What a spawn makes is vanilla's from then on: the core moves it and saves it with the world, and it has no number of the plugin. Items and carts are named by UUID, as placed entities are ([ADR-0518](ADR-0518-plugins-name-placed-entities-by-uuid.md)). The changes are causes, as those of `host:blocks/write` are ([ADR-0369](ADR-0369-plugins-cause-what-vanilla-causes.md)): they apply at the end of the tick, after earlier writes, and share the limit of 256 for each plugin and tick.

A plugin learns that a minecart is on a block from the cart's position, or from the entity contact of a block that it claims.

## Consequences

- A plugin cannot remove or follow what it spawned other than as it finds any item or cart.
- `take-item` does not say how much it took. A move into a container is one step, `move-item-into`, so that no item is duplicated.
- A projectile is named by the item that shoots it. Tridents, fireballs of ghasts and eyes of ender are not among them.
- A firework rocket is not saved, as one that a player launches.
- What is spawned has no cap of its own beyond the limit for each tick.
- The UUID of a cart changes when the world is loaded again.

# ADR-0421. Every source of damage goes to carts through one rule

## Context

Hits, projectiles, explosions, fire and lava damage carts, and vanilla decides all of them in one place.

## Decision

- `orewyn::kernel::minecart` has one `Harm`: its amount, who did it, whether it ignites (fire and explosions) and the push. Every source uses it, and it alone decides whether the cart wobbles, lights, is taken away or breaks into its item.
- Fire and lava are found in the block tick, which cannot drop items. It notes the broken cart, and the end of the tick removes it.
- A cart does not burn on after it has left the fire, and a burning arrow does not set a cart without TNT alight. Any lava block that the cart reaches into counts, whatever its level.
- A wind burst pushes carts and does not harm them, so it does not go through `Harm`, as in vanilla.

## Consequences

- Explosions reach the carts of loaded chunks only.

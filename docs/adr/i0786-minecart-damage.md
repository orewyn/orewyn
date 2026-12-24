# i0786. Every source of damage goes to carts through one rule

Status: accepted

## Context

Only a player's hit damaged every cart. Fire and burning arrows reached TNT carts
([ADR i0722](i0722-tnt-minecart.md)), and explosions and other projectiles reached none. Vanilla
decides all of these in one place (`VehicleEntity.hurtServer`).

## Decision

- `orewyn::kernel::minecart` has one `Harm`: its amount, who did it, whether it ignites (fire
  and explosions) and the push. Hits, projectiles, explosions, fire and lava all use it, and it
  alone decides whether the cart wobbles, lights, is taken away or breaks into its item.
- Fire and lava are found in the block tick, which cannot drop items. It notes the broken cart,
  and the end of the tick removes it.
- A cart does not burn on after it has left the fire, and a burning arrow does not set a cart
  without TNT alight. Any lava block that the cart reaches into counts, whatever its level.
- A wind burst (a wind charge or the Wind Burst enchantment) pushes carts and does not harm
  them, so they neither wobble nor break nor light, as in vanilla's `ServerExplosion` with a
  calculator that damages no entity. It therefore does not go through `Harm`.

## Consequences

A new source of damage only has to say what its `Harm` is. Explosions reach the carts of loaded
chunks only, and the region bound of [ADR i0202](i0202-explosions.md) still has to count the
reach of a TNT cart.

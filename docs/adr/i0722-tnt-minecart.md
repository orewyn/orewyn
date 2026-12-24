# i0722. The TNT minecart is a cart kind with its own fuse

Status: accepted

## Context

The TNT minecart ([ADR i0634](i0634-minecart-kinds.md)) is lit and set off by rails, falls,
walls, fire and projectiles, and explodes with the service of
[ADR i0202](i0202-explosions.md). What damages carts of every kind is
[ADR i0786](i0786-minecart-damage.md).

## Decision

- The fuse, the power, the speed factor and the fall are the state of `CartKind::Tnt`, saved as
  vanilla's `fuse`, `explosion_power`, `explosion_speed_factor` and `fall_distance`. Who lit the
  cart is not saved, as in vanilla's own save.
- The tick of the cart reports landings, collisions and activator rails, and the TNT code of the
  minecart module decides what they do, in vanilla's order.
- Fire, lava and explosions light the cart at the first touch, so one TNT cart lights another.
  A burning arrow sets it off at once.
- A landing on a stalagmite tip counts as any other; vanilla adds 2.5 blocks to that fall.
- A speed-scaled power makes the explosion larger than a TNT's, at most a radius of 11.5 for the
  default cart. It reads the whole world, so region scopes do not limit it.

## Consequences

Recorded rides cover when a cart is set off, not how much its explosion takes, which is random.
The reach bound of [ADR i0202](i0202-explosions.md) holds for TNT only: merging regions for
explosions has to take the cart's reach into account.

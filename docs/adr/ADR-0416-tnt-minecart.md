# ADR-0416. The TNT minecart is a cart kind with its own fuse

## Context

A TNT minecart is lit and set off by rails, falls, walls, fire and projectiles, and explodes as other explosions do ([ADR-0271](ADR-0271-explosions.md)).

## Decision

- The fuse, power, speed factor and fall are the state of `CartKind::Tnt`, saved as vanilla's `fuse`, `explosion_power`, `explosion_speed_factor` and `fall_distance`. Who lit the cart is not saved, as in vanilla.
- The tick of the cart reports landings, collisions and activator rails, and the TNT code of the minecart module decides what they do, in vanilla's order.
- Fire, lava and explosions light the cart at the first touch, so one TNT cart lights another. A burning arrow sets it off at once.
- A landing on a stalagmite tip counts as any other; vanilla adds 2.5 blocks to that fall.
- A speed-scaled power makes the explosion larger than a TNT's, at most a radius of 11.5 for the default cart.

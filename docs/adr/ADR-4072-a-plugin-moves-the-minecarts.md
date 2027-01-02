# ADR-4072. A plugin moves the minecarts

## Context

[core.md](../design/core.md#the-line) gives rails and minecarts to plugins, and Fallow cannot own how a cart rides while the core moves every cart in each tick ([#4072](https://github.com/orewyn/orewyn/issues/4072)).

## Decision

- A plugin claims the movement of every minecart with `minecarts = true` and the permission `host:blocks/behaviour`. One plugin holds the claim, in every world, as for the [weather ticks](ADR-3980-plugins-do-what-the-weather-leaves-on-blocks.md).
- While it holds the claim, the core rides no cart: no gravity, rails, drag or turning. Once in each tick `minecart-ticks` of the behaviour export gets the carts of one world with its blocks lent, and answers a position, velocity and rotation for each.
- What the kinds do besides riding stays in the core as it is, with no new call: the slots of chest and hopper carts and what a hopper cart takes, the fuel that a furnace cart burns, what an activator rail does, the fuse and explosion of a TNT cart, and fire and lava. The move says whether something stopped the cart, which a TNT cart needs. Command and spawner carts are already a plugin's.
- Seats, the check of a rider's moves, saving, damage and the contact of a cart with a block stay. A push, a hit, an explosion and `push-cart` still change the velocity that the plugin reads, and carts that meet still push each other.
- A move is untrusted: one that is not finite, is beyond 30 million blocks or does not match the count of carts is refused, and speeds are cut to 10 blocks per tick.

## Consequences

- A cart that the plugin leaves as it is, or whose call fails, stays where it is. The claim holds when the plugin fails.
- The plugin does its own collisions, also between carts: the core keeps no cart out of blocks or out of another cart.
- A call holds at most 256 carts, so carts of different calls are not seen together.
- The core's own ride stays until Fallow runs the same, and leaves with [#1538](https://github.com/orewyn/orewyn/issues/1538).

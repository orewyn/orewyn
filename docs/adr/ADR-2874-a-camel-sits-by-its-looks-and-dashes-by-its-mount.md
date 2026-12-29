# ADR-2874. A camel sits by its looks and dashes by its mount

## Context

A camel's client reads from its data whether it sits and since when, and moves it far ahead on the jump key, which the move check of a mount refuses. When a camel sits down or gets up is vanilla behaviour, which is for the plugin of the mobs.

## Decision

The provider of mobs sits a camel down or gets it up with the `sitting` key of its looks, and the instance writes the pose and the time of the change that the client reads. The mind is told whether the rider who steers pushes forward, so that it can get a camel up. A `Mount` with `dashes` takes one dash in 55 ticks: the move check allows its distance and height, and the instance shows and sounds it. While a camel sits, the move check takes no walk.

## Consequences

A plugin that ignores `pushed` leaves the rider of a sitting camel stuck, because the client walks and is put back. The move check gives a dash about 16 blocks at full charge for a camel of vanilla, a little more than the client goes. A sitting camel keeps the box of a standing one, and gets up in water or when hurt only if its plugin says so.

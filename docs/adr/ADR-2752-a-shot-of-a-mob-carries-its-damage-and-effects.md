# ADR-2752. A shot of a mob carries its damage and effects

## Context

The provider of a world's mobs chooses how a mob shoots ([ADR-0691](ADR-0691-the-provider-of-mobs-chooses-targets-and-attacks.md)), but every arrow was a plain one. A stray's arrow slows, a bogged's poisons, and vanilla's mobs hit harder in a harder world.

## Decision

`MobShot` carries `damage`, which is added to the arrow's damage of 2 for each block a tick, and `effects`, which the arrow gives as a tipped one does, for their full time. The core keeps the flight, the armour and the knockback.

## Consequences

The layout of a shot changed, so a provider is built again with this SDK. Other projectiles ignore both fields.

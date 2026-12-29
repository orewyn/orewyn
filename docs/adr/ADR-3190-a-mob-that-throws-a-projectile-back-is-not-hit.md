# ADR-3190. A mob that throws a projectile back is not hit

## Context

[ADR-3182](ADR-3182-the-mind-of-a-mob-says-which-projectiles-it-turns-away.md) lets the mind of a mob turn projectiles away: the projectile meets the mob and does no harm. A vanilla breeze does something else. It sends the projectile back before the hit, and makes a sound. A provider cannot do this itself, because it hears of no projectile before the tick of the hit ends.

## Decision

- The mind of a mob answers a second list: the types of projectiles that its mob throws back, with the sound of it.
- The core throws one back where it meets the mob, as vanilla's `ProjectileDeflection.REVERSE` does: it keeps half its speed the other way, and its look turns by 170 to 190 degrees. It has no hit, so no `orewyn:world/projectile-hit` and no `orewyn:world/entity-damage` is raised.
- The mob that threw a projectile back last cannot be met by it, as vanilla's `lastDeflectedBy`.
- The sound is part of the answer, because only the core knows when a projectile is thrown back.

## Consequences

- A type in both lists is thrown back.
- The owner stays the owner, so a player's own arrow can hurt that player on its way back.

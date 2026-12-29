# ADR-2877. The provider of mobs shoots dragon fireballs

## Context

A plugin that provides the ender dragon had no projectile for its fireball ([#2877](https://github.com/orewyn/orewyn/issues/2877)). The fireball leaves an area effect cloud, which only the core can run and show.

## Decision

- `MobProjectile` gets `DragonFireball`. The provider decides when a mob shoots, at what and how fast. The core flies it and leaves the cloud where it meets something, as vanilla 26.4.1 does.
- The fireball itself does no damage, and no hit turns it.
- The cloud waits 20 ticks, lasts 600, grows from a radius of 3 to 7 and gives Instant Damage II to whoever stands in it, again after 20 ticks. A cloud starts on a player or mob within 4 blocks of the hit, if there is one.
- A saved cloud keeps its breath as vanilla's `custom_particle` of `minecraft:dragon_breath`, so it runs again after a restart ([ADR-2866](ADR-2866-clouds-and-rockets-are-saved.md)). A cloud with any other `custom_particle` still does not run.

## Consequences

- The numbers come from the bytecode of the vanilla jar, not from a recording.
- Collecting the breath with a glass bottle is fallow's ([fallow#581](https://github.com/orewyn/fallow/issues/581)). A plugin cannot yet shrink a cloud, which it needs for that.

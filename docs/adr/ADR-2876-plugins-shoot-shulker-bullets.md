# ADR-2876. The provider of mobs shoots shulker bullets

## Context

A plugin that provides a shulker had no projectile for it ([#2876](https://github.com/orewyn/orewyn/issues/2876)). The bullet follows its target and a player can hit it away, which the core does for every client.

## Decision

- `MobProjectile` gets `ShulkerBullet`. The provider decides when a mob shoots. The bullet follows whom the mob goes for, as vanilla 26.4.1 does, so a mob with no target shoots none. The point, speed and spread of the shot do nothing.
- A hit does 4 damage of the type `mob_projectile` and gives Levitation for 200 ticks. A player's attack takes the bullet down. In peaceful there is none.

## Consequences

- The numbers come from the bytecode of the vanilla jar, not from a recording as some other flights do.
- Arrows, thrown things and explosions pass a bullet by, where vanilla lets them take it down.
- A bullet is not saved with its chunk, where vanilla saves its target and way.
- It turns at a full cube ahead, where vanilla asks whether the top of the block can be stood on.

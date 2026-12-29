# ADR-2879. The provider of mobs shoots breeze wind charges

## Context

A plugin that provides a breeze had no projectile for it ([#2879](https://github.com/orewyn/orewyn/issues/2879)). No item shoots one, so `spawn-projectile` cannot either.

## Decision

- `MobProjectile` gets `BreezeWindCharge`. The provider decides when a mob shoots, at what and how fast. The core flies it and applies the hit and the burst, as vanilla 26.4.1 does.
- The burst has strength 3 and pushes as an explosion of that strength does. It hurts nobody and sets off the blocks that the charge of a player does. A direct hit does 1 damage.
- A player's attack sends the charge the way the player looks, as that player's own, also in its first ticks.
- A fall after the burst is not spared, as vanilla spares it only after the wind charge of a player.

## Consequences

- The numbers come from the bytecode of the vanilla jar.

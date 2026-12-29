# ADR-2875. The provider of mobs shoots ghast fireballs and wither skulls

## Context

A plugin that provides a ghast or a wither had no projectile for either ([#2875](https://github.com/orewyn/orewyn/issues/2875)). Both explode, and a player can turn a fireball back, which only the core can do for every client.

## Decision

- `MobProjectile` gets `LargeFireball`, `WitherSkull` and `BlueWitherSkull`. The provider decides when a mob shoots, at what and how fast. The core flies them and applies the hit, the explosion and a player's hit on them, as vanilla 26.4.1 does.
- A large fireball does 6 damage and explodes with strength 1. It sets fire and breaks blocks only while `mob_griefing` is on.
- A wither skull does 8 damage, or 5 magic damage without an owner, gives Wither II for 10 seconds on normal and 40 on hard, heals the mob that shot it by 5 when its blow kills, and explodes with strength 1. A blue one is dragged more and holds no block up to more than 0.8 blast resistance, but those of `minecraft:wither_immune`.
- A player's attack sends a large fireball the way the player looks, as that player's own. Wither skulls cannot be turned, as in vanilla.

## Consequences

- The numbers come from the bytecode of the vanilla jar, not from a recording as some other flights do.
- Arrows and thrown things fly past a fireball, where vanilla lets them turn it. A player's hit does not turn a wind charge yet.
- A ghast that its own fireball hits takes the damage of the hit and the blast only. What more vanilla does to it is up to the plugin that provides the ghast.

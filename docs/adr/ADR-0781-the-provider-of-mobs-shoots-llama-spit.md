# ADR-0781. The provider of mobs shoots llama spit

## Context

The shots of a plugin's mobs ([ADR-0691](ADR-0691-the-provider-of-mobs-chooses-targets-and-attacks.md)) were arrows, snowballs and small fireballs. A llama of a mob provider could not spit ([#2385](https://github.com/orewyn/orewyn/issues/2385)).

## Decision

- `MobProjectile::LlamaSpit` is a fourth projectile. The provider decides when a mob spits, at what, how fast and with what spread. The core flies it and applies the hit.
- The flight and the hit are those of vanilla's `LlamaSpit` (26.4.1): it moves, then drag 0.99 and gravity 0.06, does 1 damage of the type `spit`, and ends at the first block or entity, or one tick after it got into water. Without an owner it hurts nobody.
- It is saved with its chunk as other shots are. No item shoots it, so a plugin cannot spawn one with `spawn-projectile`.

## Consequences

- The numbers come from the bytecode of the vanilla jar, not from a recording as the other flights do.
- Vanilla also ends spit whose box lies wholly in blocks that are not air, such as tall grass. orewyn lets it fly through them.

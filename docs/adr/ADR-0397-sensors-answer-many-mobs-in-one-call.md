# ADR-0397. Sensors answer many mobs in one call

## Context

Goals and brains run in the plugin ([ADR-0273](ADR-0273-goals-and-brains-run-in-the-mob-s-own-code.md)), so sensors need the world from the host. One call for each mob would cross the boundary thousands of times a tick.

## Decision

- `host:sensors/query` has one function, `sense`: a world and a list of queries in, a ticket out. A query names an entity of the plugin, its follow range and, if it has one, its attack target.
- The kernel answers at the end of the tick, after the plugins' entity changes and block writes. The answers arrive in the next tick at `#[orewyn::sensed]`, so they are the same on any worker count.
- Each mob gets the two lists of vanilla's sensors, the living entities in its box and the players within follow range, nearest first, each marked with what vanilla's `isEntityTargetable` and `isEntityAttackable` say. Species rules, such as who never attacks whom, stay with the mob.
- The line of sight is `Physics::clip`, which projectiles use too.
- Limits: a plugin asks about at most 4,096 mobs in a tick (`busy` past that), a follow range is at most 128, and each list holds at most its 256 nearest.

## Consequences

- An answer is one tick late.
- The limits bound the work of a tick, but no budget does: 4,096 mobs in one dense crowd cast up to 256 lines of sight each. A plugin with many mobs spreads them over its ticks.

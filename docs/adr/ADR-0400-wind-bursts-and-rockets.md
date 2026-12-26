# ADR-0400. Wind charges and rockets fly by the projectile engine

## Context

A wind charge keeps its speed and a rocket climbs and slides along blocks. A wind burst changes blocks without breaking any, and a glider's client computes the boost of a rocket itself.

## Decision

- Both fly by `Flight` ([ADR-0398](ADR-0398-projectiles-fly-in-the-kernel.md)): a wind charge with no gravity and no drag, a rocket with a move of its own that collides.
- The wind burst of a wind charge and of the mace is one kernel step. It pushes players and loose entities and hurts nothing. Its rays stop at barriers and bedrock alone, and each block they reach gets a `blown` hook: `LiveBlocks::blown` for levers, buttons, bells, doors, trapdoors and gates, and `BlockBehaviour::blown` for candles.
- A fall after a burst counts only below the height at which the player was thrown.
- A rocket lit by a glider carries the glider's UUID as `MetadataValue::AttachedTo`, which the edge turns into the entity ID. The instance moves the rocket with the glider and leaves the boost to the client, as vanilla does.

## Consequences

- A rocket on a glider meets nothing on the way.
- Blast protection and explosion knockback resistance do not shorten a push.

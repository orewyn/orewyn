# i0646. Wind charges and rockets fly by the projectile engine

Status: accepted

## Context

[Issue 646](https://github.com/orewyn/orewyn/issues/646) adds wind charges and firework rockets. Neither falls as a thrown thing does: a wind charge keeps its speed, and a rocket climbs and slides along blocks. A wind burst changes blocks without breaking any, and the client of a glider computes the boost of a rocket itself.

## Decision

- Both fly by `Flight` ([ADR i0642](i0642-projectiles-fly-in-the-kernel.md)): a wind charge with no gravity and no drag, a rocket with a move of its own that collides.
- The wind burst of a wind charge and of the mace is one kernel step. It pushes players and loose entities and hurts nothing. Its rays stop at barriers and bedrock alone, and each block they reach gets a `blown` hook: `LiveBlocks::blown` for levers, buttons, bells, doors, trapdoors and gates, and `BlockBehaviour::blown` for candles.
- A fall after a burst counts only below the height at which the player was thrown.
- A rocket lit by a glider carries the glider's UUID as `MetadataValue::AttachedTo`; the edge turns it into the entity ID. The instance moves the rocket with the glider and leaves the boost to the client, as vanilla does.
- Proof: `cargo xtask projectile-record` records the flights, the blocks a burst changes, and what a burst does to a player-sized mannequin.

## Consequences

- A block that a gust works on later only adds to a `blown` hook.
- `ponytail:` a rocket on a glider meets nothing on the way, a dispenser does not shoot wind charges or rockets ([issue 680](https://github.com/orewyn/orewyn/issues/680)), and blast protection and explosion knockback resistance do not shorten a push.

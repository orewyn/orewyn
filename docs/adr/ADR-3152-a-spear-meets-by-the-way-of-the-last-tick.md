# ADR-3152. A spear meets by the way of the last tick

## Context

A spear that is held up does damage by the speed of its holder and of what it meets (vanilla's `kinetic_weapon`). The instance kept no speed of an entity: the velocity of a walking mob is what it keeps after drag, and a player's client says only where it is. A spear is combat, which stays in the core ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md), issue [#3374](https://github.com/orewyn/orewyn/issues/3374)).

## Decision

- The kernel runs the jab and the charge. Damage goes through the same stages and events as a swing ([ADR-0266](ADR-0266-melee-damage-is-a-kernel-pipeline-with-stage-events.md)). The numbers of a charge come from the `kinetic_weapon` component of the item reports.
- A player's speed is the way of its last move packet, or of its last vehicle move when it steers. It lasts one tick more, as a packet may be late.
- The speed of anything else is how far it went since the last tick. Only a player who holds a spear up keeps those positions, of what is within 12 blocks.

## Consequences

- Without a charging player the instance does no extra work for each mob.
- A charge costs a look around its holder on each tick.
- A stack that changes `kinetic_weapon` or `attack_range` in its components charges with the numbers of its item.
- A charge and a jab meet players and mobs, not boats, minecarts, end crystals or placed entities.

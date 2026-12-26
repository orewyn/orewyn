# i0199. Status effects are synced by difference

Status: accepted

## Context

Effects change from several places: the `effect` command, food and milk, later potions, beacons, mobs and plugins. Clients have to hear of each start, change and end, of the attributes that change with them, and others see their particles.

## Decision

- Whatever gives or takes an effect changes only the `Living` state of the player ([ADR 0220](0220-pure-combat-rules.md)). Once a tick the kernel compares it with what it last sent and sends the difference: `update_mob_effect`, `remove_mob_effect`, `update_attributes`, the absorption and the health. A new client, after a change of world, gets everything again.
- What others see (particles, invisibility, glowing) is part of the `Stance` of the player, so entity tracking shows it to new and old viewers.
- The effects are one enum in `orewyn::model`, in the order of vanilla's registry, so its discriminant is the protocol ID.
- Movement effects are fields of `Mover` (`MoveEffects`), checked against recorded vanilla courses in `tests/movement`.
- Effects and yellow hearts are saved as vanilla's `active_effects` and `AbsorptionAmount`.

## Consequences

- A new source of effects needs no packet code.
- A change shows at the end of the tick it happens in, and an instant effect is shown and ended in the same tick.
- Movement validation does not know the speed that jump boost and levitation add, so an amplifier that moves a player over 10 blocks a tick is set back.
- Mobs have no effects until they have health (mob AI milestone).

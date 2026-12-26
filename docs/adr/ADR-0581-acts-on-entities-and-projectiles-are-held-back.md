# ADR-0581. Acts on entities and projectiles are held back

## Context

Cancelling a use of an entity is too coarse, because one click does different things by what the hand holds and what the entity is. Arrows that hit and fish that bite come from no click at all.

## Decision

Nine events, each with `cancel`: `orewyn:player/leash-entity`, `unleash-entity`, `shear-entity`, `fish`, `shoot`, `edit-stand`, `break-hanging`, `place-hanging` and `orewyn:world/projectile-hit`. `shear-entity` has `drops`, `fish` has `catch` and `experience`, and `shoot` has `speed` in thousandths of a block per tick.

An act that no plugin watches happens at once. A watched act changes nothing until its event is applied, which does it against what there is then, and refuses it if it can no longer be done ([ADR-0358](ADR-0358-break-and-place-events-hold-the-act-back.md), [ADR-0361](ADR-0361-item-events-hold-the-act-back.md)). The tick does not wait. A cancel or a refusal shows the client its inventory again.

| Act | A cancel |
|---|---|
| `fish`, cast | No bobber appears. |
| `fish`, bite | A new wait starts. |
| `fish`, miss | The fish stays on the hook for another bite. |
| `fish`, reel | The line stays out. |
| `projectile-hit` on an entity | The projectile flies on through it, and does not ask about it again. |
| `projectile-hit` on a block | An arrow or a trident sticks and does nothing to the block. Anything else is gone. |

- `projectile-hit` is raised for what has an effect on a hit. A bobber raises it when it hooks an entity, not when it touches a block. A rocket raises it for a block only when it has stars.
- A riptide throw and a firework that boosts a glide raise no `shoot`. Dispensers and mobs raise no `shoot` and no player act.
- The drop methods of the SDK (`add_drop`, `remove_drop`, `set_experience`) are one method each over every event that has the field.

## Consequences

- A watched act lands one tick later than in vanilla. A watched hit holds the projectile where it was for that tick.
- A stand gives up its pieces from the head down, not by the height of the click, does not swap one piece for another, and is not broken. A frame or painting is not popped off when its support goes.
- A plugin defines events only in its own namespace, so one that takes over such an act with mobs of its own cannot raise these events.

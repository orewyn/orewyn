# i1601. Acts on entities and projectiles are held back

Status: accepted

## Context

A plugin could cancel a hit or a use of an entity, but it did not hear what the use did: a lead tied, a sheep shorn, a line cast, an arrow loosed. Cancelling the use is too coarse, because one click does different things by what the hand holds and what the entity is. Arrows that hit and fish that bite come from no click at all.

Until now orewyn also let a player hang frames and paintings and place stands, but not put an item on them, take one, or break a frame or a painting.

## Decision

Nine events, each with `cancel`: `orewyn:player/leash-entity`, `unleash-entity`, `shear-entity`, `fish`, `shoot`, `edit-stand`, `break-hanging`, `place-hanging` and `orewyn:world/projectile-hit`. `shear-entity` has `drops`, `fish` has `catch` and `experience`, and `shoot` has `speed` in thousandths of a block per tick.

They follow [i0511](i0511-break-and-place-events-hold-the-act-back.md) and [i0514](i0514-item-events-hold-the-act-back.md). An act that no plugin watches happens at once. A watched act changes nothing until its event is applied, which does it against what there is then, and refuses it if it can no longer be done. The tick does not wait. A cancel or a refusal shows the client its inventory again.

What a cancel does where there is no click to undo:

| Act | A cancel |
|---|---|
| `fish`, cast | No bobber appears. |
| `fish`, bite | A new wait starts. |
| `fish`, miss | The fish stays on the hook for another bite. |
| `fish`, reel | The line stays out. |
| `projectile-hit` on an entity | The projectile flies on through it, and does not ask about it again. |
| `projectile-hit` on a block | An arrow or a trident sticks and does nothing to the block. Anything else is gone. |

`projectile-hit` is raised for what has an effect on a hit. A bobber raises it when it hooks an entity, not when it touches a block. A rocket raises it for a block only when it has stars.

A riptide throw raises no `shoot`, as nothing leaves the hand. A firework that boosts a glide is not a shot. Dispensers and mobs raise no `shoot`, and no player act.

The drop methods of the SDK (`add_drop`, `remove_drop`, `set_experience`) are one method each over every event that has the field, so that `Decisions::new()` still takes its event from the handler's return type.

For `edit-stand` and `break-hanging`, orewyn gets the vanilla acts that they name, in a first form: a stand gives up its pieces from the head down and not by the height of the click, does not swap one piece for another, and is not broken. A frame or painting is not popped off when its support goes.

An act that another plugin takes over with mobs of its own cannot be raised by that plugin under these names: a plugin defines events only in its own namespace. No plugin takes over one of these acts today. That needs its own decision when one does.

## Consequences

A claim or a game mode stops one act without stopping every use of an entity. A watched act lands one tick later than in vanilla. A watched hit holds the projectile where it was for that tick.

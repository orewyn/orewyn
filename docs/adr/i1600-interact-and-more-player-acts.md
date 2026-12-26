# i1600. One event for every click, and more acts that wait for plugins

Status: accepted

## Context

A plugin that wants to know how a player uses a block, an item or the air has to join four events, and a client sends two packets for some clicks. Stepping on a plate, the text of a sign, a book, the book of a lectern, an enchantment and experience raise no event that can stop them ([issue 1600](https://github.com/orewyn/orewyn/issues/1600)).

## Decision

- `interact` is made in the SDK from `swing`, `dig` (start), `use-on-block`, `use-item` and `step-on-block`. There is no new host event: a cancel of `interact` is the cancel of the event it was made from. A plugin with `#[orewyn::interact]` subscribes all five and has no `on` handler for one of them, which the macro checks.
- The kernel puts on `swing`, `dig` and the two uses what `interact` needs: the item, the block, the point, and whether a use of an item follows a click on a block or an entity (the same hand within 2 ticks). Such a use is no interaction of its own, so one click gives one call for each hand.
- A cancelled `use-on-block` also refuses the use of the item that follows from the same click. Without this, a cancelled click with an ender pearl would still throw it.
- The point of a dig is computed from the look of the player, as the packet has none.
- `step-on-block`, `edit-sign`, `edit-book`, `take-lectern-book`, `enchant-item` and `experience` are new events; `swing` and `held-slot` get `cancel`. An act that no plugin watches happens at once. One that a plugin watches changes nothing until the decision is applied ([ADR i0511](i0511-break-and-place-events-hold-the-act-back.md), [ADR i0514](i0514-item-events-hold-the-act-back.md)); the tick does not wait.
- A player on a plate or a wire is left out of the contacts until the answer, and stays out after a cancel until it steps off. So one step gives one event.
- Digs and uses that follow a held-slot switch wait behind it. After a refusal the client is sent the old slot once every switch is answered.
- Lines and pages are lists, so the field rules gain the value type `strings`.
- `experience` covers orbs, advancements, a plugin's `give_experience` and the payments of the enchanting table and the anvil. A death is decided by `death`, and a cancel here would give the player the orbs and the experience. A plugin that sets a level or the progress states a result, not a gain.
- `cost` of `enchant-item` is the levels that the press takes, as the player needs the offer's level or the cost, whichever is higher.
- Two things that the events need did not exist and are added: the `edit_book` packet, and the trampling of farmland by players.

## Consequences

A wand or a protection plugin is one handler. Each watched act happens one tick later than in vanilla. A drop in the same tick as a switch of the held slot takes the old slot. Mobs raise no `step-on-block` and trample no farmland.

A breaking change: `swing` and `held-slot` now have a field to decide, so a manifest that subscribes to one of them for a `react` handler must say `react = true`. Without it the plugin counts as deciding and its `react` handler does not run.

# ADR-0580. One event for every click, and more acts that wait for plugins

## Context

A plugin that wants to know how a player uses a block, an item or the air would have to join four events, and a client sends two packets for some clicks. Plates, signs, books, lecterns, enchanting and experience need events that can stop them.

## Decision

- `interact` is made in the SDK from `swing`, `dig` (start), `use-on-block`, `use-item` and `step-on-block`. It is no host event: a cancel of `interact` cancels the event it was made from. A plugin with `#[orewyn::interact]` subscribes all five and has no `on` handler for one of them, which the macro checks.
- The kernel puts on `swing`, `dig` and the two uses the item, the block, the point, and whether a use of an item follows a click on a block or an entity (the same hand within 2 ticks). Such a use is no interaction of its own, so one click gives one call for each hand. The point of a dig is computed from the look of the player.
- A cancelled `use-on-block` also refuses the use of the item that follows from the same click.
- `step-on-block`, `edit-sign`, `edit-book`, `take-lectern-book`, `enchant-item` and `experience` are events, and `swing` and `held-slot` have `cancel`. An act that no plugin watches happens at once. A watched one changes nothing until the decision is applied ([ADR-0358](ADR-0358-break-and-place-events-hold-the-act-back.md), [ADR-0361](ADR-0361-item-events-hold-the-act-back.md)); the tick does not wait.
- A player on a plate or a wire is left out of the contacts until the answer, and stays out after a cancel until it steps off.
- Digs and uses that follow a held-slot switch wait behind it. After a refusal the client is sent the old slot once every switch is answered.
- Lines and pages are lists, with the field type `strings`.
- `experience` covers orbs, advancements, a plugin's `give_experience` and the payments of the enchanting table and the anvil. A death is decided by `death`. A plugin that sets a level or the progress states a result, not a gain.
- `cost` of `enchant-item` is the levels that the press takes, as the player needs the offer's level or the cost, whichever is higher.

## Consequences

- Each watched act happens one tick later than in vanilla. A drop in the same tick as a switch of the held slot takes the old slot.
- Mobs raise no `step-on-block` and trample no farmland.
- A manifest that subscribes to `swing` or `held-slot` for a `react` handler must say `react = true`, or the plugin counts as deciding and the handler does not run.

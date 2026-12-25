# i0961. Effect changes wait for the plugins

Status: accepted

## Context

A plugin could neither hear nor refuse a change of a player's status effects. Commands, food, potions, beacons, conduits, poisonous air and other plugins all give or take them.

## Decision

- One event, `orewyn:player/effect-change`, with `action` `add` or `remove`, and the fields `cancel`, `amplifier` and `duration`. The last two apply to `add` only.
- As for items ([ADR i0514](i0514-item-events-hold-the-act-back.md)), what no plugin watches happens at once, and what one watches changes nothing until the event is applied. The change travels in the event, so a cancel has nothing to undo.
- Every source raises it, also a plugin's own `add_effect`. Taking all effects raises one event for each.
- An effect that runs out and the effects that a death ends raise none: a plugin cannot keep them.
- An instant potion, thrown or drunk, acts without becoming an effect of the player and raises none.

## Consequences

- With a plugin on the event, a change happens one tick later than in vanilla.
- A command reports success for a change that a plugin then refuses.
- A beacon, a conduit or poisonous air raise the event each time they refresh an effect.
- The six questions of the [security standards](../design/security.md): no new packet, host import, file, listener or config key. What waits is bounded by the sources of one tick and is raised in the next.

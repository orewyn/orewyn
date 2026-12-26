# ADR-0437. Effect changes wait for the plugins

## Context

Commands, food, potions, beacons, conduits, poisonous air and other plugins give or take status effects, and a plugin must be able to refuse a change.

## Decision

- One event, `orewyn:player/effect-change`, with `action` `add` or `remove`, and the fields `cancel`, `amplifier` and `duration`. The last two apply to `add` only.
- As for items ([ADR-0361](ADR-0361-item-events-hold-the-act-back.md)), what no plugin watches happens at once, and what one watches changes nothing until the event is applied.
- Every source raises it, also a plugin's own `add_effect`. Taking all effects raises one event for each.
- An effect that runs out and the effects that a death ends raise none: a plugin cannot keep them.
- An instant potion, thrown or drunk, becomes no effect of the player and raises none.

## Consequences

- A watched change happens one tick later than in vanilla.
- A command reports success for a change that a plugin then refuses.
- A beacon, a conduit or poisonous air raise the event each time they refresh an effect.

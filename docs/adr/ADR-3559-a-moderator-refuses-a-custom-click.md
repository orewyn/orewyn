# ADR-3559. A moderator refuses a custom click

## Context

The payload of `orewyn:player/custom-click` can hold text that a player typed in a dialog of a data pack, and a modified client writes any text there. The event had no field, so no moderator could stop a plugin that shows it.

## Decision

- The event has a `cancel` field, which fails open, as those of [ADR-3524](ADR-3524-a-moderator-refuses-text-that-another-plugin-asked-for.md). A moderator that must not fail sets `closed = true` ([ADR-3521](ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)).
- A cancelled click reaches no plugin, and raises nothing in its place: no plugin asked for it, so none waits for an answer.
- The event has a `reason` field and is a kind of `#[orewyn::moderate]` ([ADR-3526](ADR-3526-one-handler-moderates-every-typed-text.md)). The handler gets the payload of a click that is no sign's.
- A player whose click was not checked is told so, at most once in 5 seconds, if the click is no sign's and has a payload.

## Consequences

- A plugin that reacts to the event now needs `react = true` in its manifest. A plugin built before this must be built again.
- The check covers the ID and the payload of a click on a sign too, which the sign holds and the player did not type.

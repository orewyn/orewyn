# ADR-3524. A moderator refuses text that another plugin asked for

## Context

`orewyn:player/menu-text`, `dialog-answer` and `sign-answer` carry text that a player types and had no field, so a mail, shop or nickname plugin showed text that no moderator could stop. These plugins react to the event, and a cancelled event has no reaction, so they would not learn that no answer comes.

## Decision

- The three events have a `cancel` field, which fails open. A moderator that must not fail sets `closed = true` ([ADR-3521](ADR-3521-a-required-check-refuses-what-it-did-not-answer-about.md)).
- A cancelled one raises `orewyn:player/answer-refused` with the ID of the plugin that asked and its number for the screen, and without the text. Plugins react to it.
- A player whose text was not checked is told so. For anvil text, which is one event for each key, at most once in 5 seconds.

## Consequences

- A plugin that reacts to one of the three events now needs `react = true` in its manifest, as for every event that can be cancelled. A plugin built before this must be built again.
- A refusal closes nothing and opens nothing: the plugin that asked shows its screen again if it wants to.

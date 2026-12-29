# ADR-1619. Plugins hear what a player did

## Context

A plugin that counts vanilla's statistics, such as `fallow:statistics`, needs every act that Orewyn counts. The events that hold an act back tell what a player is about to do, not what came of it, and several acts had no event at all.

## Decision

- Orewyn raises one event after each such act: `orewyn:player/used`, `crafted`, `dropped`, `picked-up`, `mined`, `broke`, `interacted`, `fell`, `hurt`, `hit`, `died` and `quit`. A plugin reacts to them; nothing waits for an answer.
- They are raised from the places where Orewyn counts, before the check of `vanilla:statistics`, so a plugin gets them with Orewyn's counting off.
- `interacted` names the act as vanilla names its statistic, so that a new interaction needs no new event.
- `quit` is posted before the player is removed, so the handle still works and a write is saved.
- The events that hold an act back stay as they are. A plugin that only watches uses these.

## Consequences

An act costs an event only while a plugin listens. A stop of the instance raises no `quit`. A name of `interacted` is vanilla's, so vanilla can change it with a new version.

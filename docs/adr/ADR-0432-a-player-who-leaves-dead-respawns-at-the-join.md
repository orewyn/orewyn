# ADR-0432. A player who leaves dead respawns at the join

## Context

A player saved alive at their respawn point would come back where a removed bed had been, and an anchor would keep its charge ([ADR-0270](ADR-0270-death-and-respawn.md)).

## Decision

- A dead player is saved where they died, with a `Health` of 0, as vanilla writes it. In a hardcore world the saved game mode is spectator.
- A player who joins with a health of 0 takes the respawn of the death screen's button at once, and stays dead while the chunk of the point loads.
- Vanilla shows the death screen again. orewyn does not ask a second time: there is nothing else to choose there but the title screen.

## Consequences

- Player data that vanilla saved for a dead player also leads to a respawn.

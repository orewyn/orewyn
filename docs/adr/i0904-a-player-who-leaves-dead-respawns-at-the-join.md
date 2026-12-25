# i0904. A player who leaves dead respawns at the join

Status: accepted

## Context

A player that left from the death screen was saved alive at its respawn point ([ADR i0200](i0200-death-and-respawn.md)). Nothing looked at the bed or the anchor, so it came back where a removed bed had been, and an anchor kept its charge.

## Decision

- A dead player is saved where it died, with a `Health` of 0, as vanilla writes it. In a hardcore world its saved game mode is spectator.
- A player that joins with a health of 0 takes the respawn of the death screen's button at once. It stays dead while the chunk of its point loads.
- Vanilla shows the death screen again instead. orewyn does not ask a second time: there is nothing else to choose there but the title screen.

## Consequences

- One path decides where a dead player comes back, with the same message and the same charge.
- Player data that vanilla saved for a dead player also leads to a respawn, not to a healthy player where it died.

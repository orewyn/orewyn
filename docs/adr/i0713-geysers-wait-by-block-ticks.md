# i0713. A geyser waits by scheduled block ticks

Status: accepted

## Context

Vanilla's potent sulfur has a block entity that counts down between eruptions, sickens who breathes its gas and pushes who stands in its column. A block provider has scheduled ticks, sees no players and does not know the world seed.

## Decision

Dormant and erupting potent sulfur schedule one block tick for the whole countdown, drawn from the position. The kernel looks for the gas itself, around each player who has water up to its chin, every ten ticks. The push is left to the client, which runs it for its own player.

## Consequences

No block entity ticks. A geyser does not erupt at the times that vanilla would, other entities are not pushed by it, and the gas passes through walls.

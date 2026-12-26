# ADR-0493. Mobs take harm from their surroundings by the code of players

## Context

The surroundings hurt players ([ADR-0267](ADR-0267-environment-damage-reads-the-blocks-around-a-player.md)), and vanilla hurts mobs by the same code.

## Decision

- The blocks around a body, the fire, air and cold counters and the landing of a fall take a position and a size, not a player.
- Each tick the kernel runs them for every simulated mob that has health, and each harm goes through the same stages as a hit. A mob keeps its counters with its wounds.
- These vanilla differences stay: players stand 20 ticks in fire before they catch and mobs none, the world border hurts only players, and the game rules that turn kinds of damage off are about players.

## Consequences

A rule added for players hurts mobs too. Every such mob looks up the blocks around it in each tick, on the tick thread.

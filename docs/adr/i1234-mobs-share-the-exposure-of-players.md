# i1234. Mobs take harm from their surroundings by the code of players

Status: accepted

## Context

The surroundings hurt players ([ADR i0197](i0197-environment-damage-reads-the-blocks-around-a-player.md)), and mobs that can be hurt took nothing from them. Vanilla runs both through `Entity.baseTick` and `LivingEntity.baseTick`.

## Decision

The blocks around a body, the fire, air and cold counters and the landing of a fall take a position and a size, not a player. Each tick the kernel runs them for every mob that has health and is simulated, and each harm goes through the same stages as a hit. A mob keeps its counters with its wounds. Vanilla differences that stay: players stand 20 ticks in fire before they catch and mobs none, the world border hurts only players, and the game rules that turn kinds of damage off are about players.

## Consequences

A block or a rule that is added for players hurts mobs too. Every simulated mob with health looks up the blocks around it in each tick, on the tick thread.

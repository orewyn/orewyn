# i0256. The kernel ticks the weather, and the block behaviour applies it

Status: accepted

## Context

[ADR 0185](0185-the-world-rules-crate.md) built the weather cycle as pure rules in `orewyn::vanilla::rules`, and nothing ran it. The kernel must not depend on the vanilla providers, yet it has to count the timers, tell clients and save the state. Ice, snow and what rain does to a block need biome temperatures, which only the vanilla blocks read.

## Decision

- The saved state and the levels (`Weather`, `WeatherLevels`, `tick`) are `orewyn_shared::world::weather`, drawn from `TickRandom`; `orewyn::vanilla::rules::weather` re-exports them. As [the game rules](0663-the-kernel-holds-the-game-rules.md), the kernel reads them through `orewyn::model::rules::SavedWeather`, ticks them and tells the players. Worlds of one save share the weather; each has its own levels.
- `BlockView` gives `raining` and `motion_surface`, so that a behaviour can tell whether rain falls on a block.
- `BlockBehaviour::weather_tick` is one tick of a column: the kernel picks the columns as vanilla does, and `vanilla:blocks` freezes water, lays snow and fills cauldrons. `BlockBehaviour::rains_at` answers the kernel where it must know itself, such as for a burning player.

## Consequences

A world with other block behaviours gets no ice or snow. Ice and snow that the weather makes raise no plugin event, so a plugin cannot cancel them. The draws are orewyn's own, as vanilla's are unseeded. A replay starts from clear weather.

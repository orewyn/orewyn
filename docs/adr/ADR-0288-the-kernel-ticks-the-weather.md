# ADR-0288. The kernel ticks the weather, and the block behaviour applies it

## Context

The kernel must not depend on the vanilla providers, yet it counts the weather timers, tells clients and saves the state. Ice, snow and what rain does to a block need biome temperatures, which only the vanilla blocks read.

## Decision

- The saved state and the levels (`Weather`, `WeatherLevels`, `tick`) are `orewyn_shared::world::weather`, drawn from `TickRandom`; `orewyn::vanilla::rules::weather` re-exports them.
- The kernel reads them through `orewyn::model::rules::SavedWeather`, ticks them and tells the players. Worlds of one save share the weather; each has its own levels.
- `BlockView` gives `raining` and `motion_surface`, so that a behaviour can tell whether rain falls on a block.
- `BlockBehaviour::weather_tick` is one tick of a column: the kernel picks the columns as vanilla does, and `vanilla:blocks` freezes water, lays snow and fills cauldrons. `BlockBehaviour::rains_at` answers the kernel where it must know itself.

## Consequences

A world with other block behaviours gets no ice or snow. Ice and snow that the weather makes raise no plugin event, so a plugin cannot cancel them. The draws are orewyn's own, as vanilla's are unseeded. A replay starts from clear weather.

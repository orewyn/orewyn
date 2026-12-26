# ADR-0502. Spawning draws the looks of a new mob

## Context

Vanilla's `finalizeSpawn` gives a new mob a variant or colour by its biome and makes some of a herd babies, which depends on biome data and the mobs before it in the group.

## Decision

- `Spawning::looks` of the provider answers with keys of the appearance table and whether the mob is a baby, and takes what the group has in common. `vanilla:spawning` asks it for each mob of a group or herd and puts the answer on the `NewMob`; the kernel asks for a mob that comes alone.
- The variants come from the `spawn_conditions` of the data.
- The random numbers of looks are drawn apart from those of placement, so positions stay vanilla's.
- A plugin's mob gets none. `/summon` with data draws none, as vanilla does.

## Consequences

Looks follow vanilla's odds, not its draws.

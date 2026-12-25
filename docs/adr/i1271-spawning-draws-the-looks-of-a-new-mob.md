# i1271. Spawning draws the looks of a new mob

Status: accepted

## Context

Vanilla's `finalizeSpawn` gives a new mob a variant or colour by its biome and makes some of a herd babies. What it draws depends on the biome data and on the mobs before it in the group, which only the spawn cycle knows.

## Decision

`Spawning::looks` of the provider answers with the keys of the appearance table and whether the mob is a baby, and takes what the group has in common. `vanilla:spawning` asks it for each mob of a group or herd and puts the answer on the `NewMob`; the kernel asks for one that comes alone. The variants come from the `spawn_conditions` of the data. The random numbers of looks are drawn apart from those of placement, so positions stay those of vanilla. A plugin's mob gets none. `/summon` with `{}` draws none, as vanilla skips `finalizeSpawn` for a mob summoned with data.

## Consequences

A new animal needs its row in one module. Looks are not vanilla's own draws, only its odds. A test that needs a plain sheep summons it with `{}`.

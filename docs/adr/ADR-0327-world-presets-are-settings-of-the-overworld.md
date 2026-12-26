# ADR-0327. World presets are settings of a world, kept with the world

## Context

Vanilla's `level-type` and `generator-settings` pick another overworld (flat, large biomes, amplified or a single biome) and keep the choice in `world_gen_settings.dat`.

## Decision

- A preset is a setting of a world (the world keys `preset`, `biome` and `flat`), not a generator ID of its own.
- The preset travels to the generator in `WorldCtx`, so one registered generator serves worlds of every preset.
- A preset other than normal that storage holds wins over the config. A stored normal does not, because orewyn writes it for every new world and a conversion from Slime or Polar, which keep no preset, writes it too. `WorldStorage` reads it (`preset`) and writes it for a new world (`world_ready`).
- A generator in the file that is none of these presets, or that names what only a data pack has, is not used.

## Consequences

Changing `preset` of a world with a stored preset other than normal does nothing. Temporary worlds from no template are normal worlds.

# World presets are settings of `vanilla:overworld`, kept with the world

- Status: accepted
- Date: 2026-12-24

## Context

Vanilla's `level-type` and `generator-settings` pick another overworld: flat, large biomes, amplified or a single biome. Vanilla keeps the choice in `world_gen_settings.dat`. orewyn names a generator by plugin ID, and ignored that file apart from the seed, so a superflat vanilla world grew normal terrain at its edge ([#421](https://github.com/orewyn/orewyn/issues/421)).

## Decision

- A preset is a setting of `vanilla:overworld` (the world keys `preset`, `biome` and `flat`), not a generator ID of its own. The world that orewyn makes by default, and any vanilla world, then keeps its terrain with no change to the config.
- The preset travels to the generator in `WorldCtx`, so one registered generator serves worlds of every preset, and keeps what it caches apart for each.
- As with the seed, a preset that storage holds wins over the config. `WorldStorage` reads it (`preset`) and writes it for a new world (`world_ready`). Slime and Polar have no place for it.
- A generator in the file that is none of these presets is not read, so a world that opened before still opens.

## Consequences

Changing `preset` of a world that already exists does nothing. A plugin generator sees no preset. Temporary worlds from no template are normal worlds.

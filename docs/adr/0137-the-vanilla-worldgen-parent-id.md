# 0137. The vanilla generators, their stems and the `vanilla:worldgen` parent ID

Status: accepted

## Context

The Nether milestone adds `vanilla:nether` beside `vanilla:overworld`, and the End milestone adds the End. Both milestones want one crate that generates every dimension, and an admin who can turn one generator off and keep the others. A plugin ID gets its parent from the text before its last `/`, and `vanilla:overworld` has none, while renaming it would break every config that names it.

## Decision

- The generator has no dimension of its own. A `Stem` (vanilla's `LevelStem`) holds what differs: the generator ID, the dimension type, the extent of the level, whether a ceiling closes it, the noise settings file and a function that makes the biome source. Sea level, fluid, noise heights, random algorithm, aquifers, material rule and router come from the noise settings; carvers and features from the biomes.
- A biome source is a `BiomeProvider`. The overworld and the Nether use `MultiNoise`; a source that is not a climate search implements the trait.
- The vanilla generators stay `vanilla:overworld` and `vanilla:nether`. `vanilla:worldgen` is a declared group, not a prefix: the server asks `Toggles::enabled_in(id, group)`. A setting on the generator wins over the group's.
- A world that names a generator that `[plugins]` turns off stops the start.
- A dimension with a ceiling has no vanilla world spawn. orewyn takes the highest floor under the ceiling near the origin.

## Consequences

The End is one more `Stem`, a `BiomeProvider` and whatever its density functions need. Another group of first-party plugins that does not share a prefix uses the same call. The group is known to the server only; a manifest cannot declare one.

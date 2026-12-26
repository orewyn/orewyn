# 0122. Surface rules are read from the data, and conditions read the world through one environment

Status: accepted

## Context

The 1.18 surface rules were Java code (`SurfaceRuleData`). In 26.4.1 they are JSON in `worldgen/material_rule` and `worldgen/material_condition`, parsed into `MaterialRule` and `MaterialCondition` and compiled against a `MaterialRuleContext`. The same tree holds the bedrock floor, the ore veins, the surface and the stone. The conditions need the surface depth noise, the biome at the block, the preliminary surface level, named noises and random factories, and the biome temperature, which uses simplex noise.

## Decision

- `terrain::material::Loader` reads rules and conditions from the extracted JSON, with a hook for rule types owned by other modules (`ore_vein`). A datapack that adds a rule or condition type fails to load with a message that names the type.
- The conditions (`biome`, `noise_threshold`, `vertical_gradient`, `y_above`, `water`, `temperature`, `steep`, `not`, `hole`, `above_preliminary_surface`, `stone_depth`) and `bandlands` implement the framework traits. Per-column and per-block caching follows vanilla's `LazyXZCondition` and `LazyYCondition` through the context counters.
- The context reaches the world through one `SurfaceEnv`: the random state, the `MaterialSystem`, a biome lookup and a preliminary surface lookup. The chunk filling code supplies the two lookups, so this module knows nothing about chunks. `set_preliminary_surface` gives the context the chunk's prefilled values, as vanilla's `getMinSurfaceLevel` reads them.
- `SimplexNoise` and `BiomeTemperature` (height adjusted temperature, the frozen modifier) are ported because `temperature` and the frozen ocean icebergs need them. Simplex noise for the End (the End milestone) is the same class.
- The conditions' `possibleBiomes` shortcut (always true or always false when the chunk's biomes decide it) is not ported: it never changes a result.

## Consequences

- The whole overworld rule tree without ore veins matches the server on 2,048 synthetic columns, for two seeds and 40 biomes.
- A new condition type is one file in `conditions/` and one arm in `load.rs`.

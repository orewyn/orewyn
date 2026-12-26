# 0104. Vanilla 26.4.1 noise is float and batched, and orewyn ports both paths

Status: accepted

## Context

The overworld milestone prompt describes terrain as the 1.18 design: double precision noise, a density function tree compiled with `flat_cache`, `cache_2d`, `interpolated` and `cache_all_in_cell`, and cell interpolation. The `synth` and `densityfunction` packages of the 26.4.1 server (read from the decompiled, unobfuscated jar; never committed) are different:

- `PerlinNoise` returns `float`, takes its gradient dot products in `float`, and wraps coordinates every 2^25 blocks.
- Normal noise is a `NoiseStack` of two Perlin layers for each octave, with the amplitude as a `float`. Noise definitions with the old `firstOctave` and `amplitudes` go through `createParity`, which rescales them to the old normalisation.
- Noise has a batch path, `addToVolume`, over a `DensityVolume` and a `float` buffer. It reorders the dot product sums, so it rounds differently from the single point path.
- `NoiseBasedChunkGenerator` fills a chunk from a `DensityVolume` of 16 by height by 16 points. Density functions compile to samplers with `DensityFunctionCompiler`.

## Decision

- Track B ports the 26.4.1 code, not the 1.18 design in the prompt. Parity is with the server that the milestone names.
- Both noise paths are ported and tested bit for bit against the server's classes: `get2`, `get3` and `add_to_volume` of `PerlinNoise`, `SmearedPerlinNoise` and `NoiseStack`, and `NormalNoise.create` with its three normalisation modes.
- Steps 3 to 5 of the track (density functions, router, noise filling) are re-planned from the 26.4.1 classes before they start. The prompt's wording for them (cell interpolation, `flat_cache`) is no longer a spec. This is reported to the owner as a change from the prompt.

## Consequences

- The noise layer is done and checked. It is the same either way.
- The size of steps 3 to 5 is known only after reading `densityfunction/` (about 7,000 lines, 30 operator classes) and `NoiseChunk`, `Aquifer`, `NoiseRouterData`.
- `SimplexNoise` (used by the End islands) and `LegacyFbmInitializer` (the Nether biome noise) are left for the Nether and End milestones.

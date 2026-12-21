# loam-vanilla-gen

Purpose: `vanilla:overworld`, the vanilla overworld generator, native and Tier 1 ([ADR 0103](../../docs/adr/0103-the-vanilla-generator-crate-and-java-exact-maths.md)). It computes the same numbers as the vanilla server, bit for bit, so its maths follows Java's rules.

Public API (milestone 0.1.0, track B, in progress):

- `random`: `RandomSource` and `PositionalFactory`, with `LegacyRandom`, `XoroshiroRandom` and their factories, `JavaRandom` (`java.util.Random`), `get_seed` (`Mth.getSeed`), `java_string_hash` and `seed_from_text`.
- `noise`: `PerlinNoise`, `SmearedPerlinNoise`, `NoiseStack`, `NormalNoise` (including the old `firstOctave` and `amplitudes` form) and the octave stacks of the blended terrain noise. They compute in `f32` as 26.4.1 does, and have a batch path over a `Volume` ([ADR 0104](../../docs/adr/0104-vanilla-26-noise-is-float-and-batched.md)).
- `data`, `state`: `WorldgenData` (the worldgen JSON of `data/vanilla/<version>`) and `RandomState` (the seed and its noises).
- `density`: `compile` turns a density function JSON into a `Sampler`, which has vanilla's point path (`sample_value`) and volume path (`sample_volume`, over a `Volume` and an `f32` buffer; it rounds differently from the point path where vanilla's does). Ported: constants, `noise` with shifts, `shift`, `shift_a`, `shift_b`, `cache` (pass-through), the six binary operators, the unary ones, `clamp`, `range_choice`, `lerp`, `gradient`, `spline`, `interval_select`, `find_top_surface`, `upscale` (linear modes), `old_blended_noise`, and `blend_*` and `beardifier` without a blender or structures. The overworld router's `temperature`, `vegetation`, `continents`, `erosion`, `depth`, `ridges`, `final_density` and `chunk_surface_level` match the server, points and volumes. Not yet: caches that read a chunk's cell buffer (the chunk filling thread brings them), `upscale` with only nearest neighbour or the other modes, and the `Blender`.
- `biome`: `BiomeSource`, the multi-noise search tree (built and searched as `Climate.RTree` does) over the overworld parameter list, read from `reports/biome_parameters/overworld.json` of the extracted data. 3,800 searches match the server, with the climate of 800 quart positions.
- `terrain` (in progress): `Block`, `Bound` (a density function bound to a chunk; its volume path falls back to the point path until the density thread lands it), `NoiseColumn`, and `terrain::material`, the framework of the 26.4.1 material rules (`MaterialRule`, `RuleEvaluator`, `MaterialCondition`, `ConditionEvaluator`, `MaterialContext` with the lazy per-column and per-block caches, and the `block`, `sequence` and `condition` rules). `terrain::aquifer`: the noise based aquifer and the sea fluid picker, matching the server for three seeds and nine chunks (`reference/AquiferReference.java` prints `aquifer.txt`). `NoiseChunk`, ore veins and `fillColumn` follow.
- `volume`: `Volume`, the grid of sample points of the batch path.
- `carver`: `Carver` (cave and canyon, read from `worldgen/carver`), `CarvingMask`, `generate_carving_mask` (the carvers of the 17 by 17 chunks around a chunk, as `generateCarvingMask` does) and the value providers they use ([ADR 0120](../../docs/adr/0120-carvers-write-a-mask-before-the-terrain-fills.md)). The cave, extra underground cave, canyon and Nether cave carvers match the server for three seeds and six chunks each.
- `spawn`: `parse_spawn_targets` and `find_spawn_position` (`NoiseSpawnFinder`: the climate search for the origin chunk; matches the server for seven seeds), and the part of `setInitialSpawn` that reads chunks: `spiral_chunk_offsets`, `spawn_pos_in_chunk` and `level_respawn_pos` over a `SpawnColumns` trait (heightmaps and blocks), which the kernel implements over generated chunks ([ADR 0121](../../docs/adr/0121-the-world-spawn-search.md)).
- `terrain::surface`: `MaterialSystem` (surface depth, secondary surface noise, the clay bands of the badlands) and `SurfaceExtensions` (eroded badlands pillars on a `NoiseColumn`, frozen ocean icebergs on a `BlockColumn`); both match the server (80 positions, 600 badlands columns, 1,200 iceberg columns).
- `math`: `strict_sin` and `strict_cos` (fdlibm, for arguments below 12), `sin` and `cos` (the `Mth` tables, built with a port of fdlibm's `sin`), `floor`, `lerp`, `lerp2`, `lerp3`, `smoothstep`, `pow2` and `log`, a port of fdlibm's `__ieee754_log`, which is what `StrictMath.log` runs.

Must not depend on: `loam-protocol`, `loam-edge`, `loam-kernel`, Wasmtime.

Tests compare with values recorded from the vanilla server's classes. `reference/*.java` are the programs that print them. Run one from the repository root, after `cargo xtask extract-data`, with Java 25:

```sh
CP=".cache/versions/<version>/server-<version>.jar:$(find .cache/libraries -name '*.jar' | tr '\n' ':')"
javac -cp "$CP" -d /tmp/ref crates/loam-vanilla-gen/reference/RandomReference.java
java -cp "/tmp/ref:$CP" RandomReference > crates/loam-vanilla-gen/reference/random.txt
```

`BiomeReference.java` prints `biome.txt`. `SurfaceReference.java` prints `surface.txt`: surface depth, clay bands and the surface extensions. `SpawnReference.java` prints `spawn.txt`: the block X and Z that `NoiseSpawnFinder` finds for seven seeds. `CarverReference.java` prints `carver.txt`: a hash of what each carver removes from a chunk, and the hashes of the sine and cosine tables. `DensityReference.java` prints `climate.txt`, the router's climate functions at fixed points. `NoiseReference.java` prints `noise.txt` the same way, and `TerrainReference.java` prints `terrain.txt` (`final_density` and `chunk_surface_level`, points and volumes), and `MathReference.java` prints `math-log.txt`; they need the server's bootstrap, which the program starts itself.

Known gap: gaussians use fdlibm `log`, while vanilla calls `Math.log` (an Intel libm routine on x86-64), so a gaussian can differ in its last bit. No terrain step draws one.

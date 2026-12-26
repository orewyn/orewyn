# Terrain generation speed

`vanilla:overworld`, `vanilla:nether` and `vanilla:end` left the core ([ADR i1535](../adr/i1535-the-core-does-not-generate-vanilla-terrain.md)). What this page says about them is what was measured before; terrain generation is now the plugin `fallow:world-gen`.

How `vanilla:overworld` gets to 1 ms a chunk with the same blocks as vanilla: what was measured, where the floor is, and the work in order of value. The decision is [ADR 0149](../adr/0149-prune-by-bounds-then-vectorise-terrain-noise.md). Status: steps 0 to 6 are built, step 2 only in part (block states are interned references, not numbers, and the rule tree is not flat); steps 7 and 8 only in part, as each step says below. The measurements below are those the design started from; today's are in [performance](performance.md#vanillaoverworld-010).

"Terrain" means what the generator does in one step today: biomes, density, aquifers, ore veins, surface rules and carvers. It does not include features or light.

## The target

| Target | Terrain, one core | Against Java |
|---|---|---|
| Minimum | 6 ms a chunk | 2 times faster |
| Goal | 2.5 ms a chunk | 5 times faster |
| Stretch | 1 ms a chunk | about 12 times faster |

- 1 ms is **CPU time on one core, for terrain, on the reference machine**. It is not wall time divided by the number of workers. On 4 cores, 1 ms of wall time a chunk needs only 4 ms of CPU, so the goal row already gives it.
- The estimated floor is 0.8 ms with AVX-512 and 1.1 ms with AVX2, so the stretch target has almost no slack. The goal row has plenty.
- A **finished** chunk also needs features and light. Light alone costs about 4 ms today ([performance](performance.md)), and features are not complete. 1 ms of CPU for a finished chunk is not a realistic target. 1 ms of wall time on 4 cores needs all steps together to stay under 4 ms of CPU.

## What was measured

Machine: 4 vCPU Intel Xeon at 2.1 GHz with AVX-512, shared cloud host. Times vary by about 30% between runs, so instruction counts (callgrind) are the more reliable comparison. orewyn is the code of PR 17 (ADR 0148). Seed 1, the same five areas of 8 by 8 chunks for orewyn and Java.

| One core, per chunk | orewyn (PR 17) | Vanilla 26.4.1, warm JIT |
|---|---|---|
| Time | 26 to 40 ms | 11 to 17 ms, usually 12 to 14 |
| Memory allocated | 46 to 49 MB in 81,000 to 101,000 calls | 1.2 to 1.4 MB |
| 4 workers, wall time | about 15 ms | about 4.5 to 5.3 ms |

The older figure of 6 ms for vanilla is its fill with ore veins and stone only. The figure here also has the biomes, the carvers and the full surface rules, which is what orewyn's figure has. It calls the server's own classes and excludes chunk scheduling, structures, features and light. The two programs match in work, not in every detail: Java's also writes its palettes, and orewyn's stops at its own buffer, before the conversion to the chunk model.

Vanilla's time splits into about 4.4 ms density and column tops, 4.8 ms fill, 0.7 to 1.2 ms block biomes, 0.4 to 1 ms noise biomes and 0.5 ms carvers.

### Where orewyn's time goes

257 million instructions a chunk. The times are the share of 27 ms.

| Stage | Instructions | Share | About |
|---|---|---|---|
| `final_density` over the chunk | 76 M | 30% | 8 ms |
| Ore veins, set up with the rules | 69 M | 27% | 7 ms |
| Columns, aquifer and rule fill | 57 M | 22% | 6 ms |
| Biome grids and block biomes | 31 M | 12% | 3 ms |
| Biomes of the 289 carver sources | 10 M | 4% | 1 ms |
| The rest: carvers, rule loading, aquifer set-up | 14 M | 5% | 1.5 ms |

- **The slow "rule set-up" is the ore veins.** Two veins each sample their density and richness for all 98,304 blocks of the chunk before any block asks. A vein is possible in 1 to 3% of the cells.
- **Perlin noise is only about 16% of the instructions** (12% in volumes, 5% at single points). SIMD alone would not reach even vanilla's speed. Most of the work is copying and interpolating full-size buffers, allocating, and comparing block names as text.
- The fill makes a new reference-counted string for many blocks and scans it for `[`.

### Most of the work cannot change a block

Two properties of the overworld's own functions, measured over 450 chunks of three seeds, in layers of 8 blocks:

- **Sky.** The terrain noise lies between -2 and 2, because each of its corner products does. Where the rest of `sloped_cheese` is below -2, the density is negative whatever the noise says. Above the aquifer and the sea that means air. This holds for 52% of the layers (35 to 57% by area). No sampled layer broke the rule.
- **Deep rock.** Where `sloped_cheese` is above 2.35, its value no longer reaches the result: the cave branch reads it only through a clamp that is then 0. This holds for another 25% of the layers.

So the 40-octave terrain noise, the most expensive function, is needed in about 23% of the layers.

Cells of 4 by 8 by 4 blocks, over 90 chunks of two seeds:

| Cell | Share |
|---|---|
| All corners negative: air or fluid, no interpolation | 67 to 68% |
| All corners positive and no noodle cave possible: rock, no interpolation | 13 to 15% |
| Corners of both signs, so interpolate | 6% |
| A noodle cave may cut it, so interpolate (overlaps the row above) | 14 to 17% |
| An ore vein is possible | 1 to 3% |

### SIMD noise gives the same bits

A prototype evaluates one octave over a column of points at a time. It was compared bit for bit with the current code on one volume of 5 by 49 by 5 points.

| Nanoseconds for each octave sample | Current | AVX2 | AVX-512 |
|---|---|---|---|
| Terrain noise, 40 octaves | 25 | 4.0 | 1.3 |
| Cave noise, 14 octaves | 15 to 18 | 3.3 | 1.4 |
| Noise of one octave pair | 11 to 18 | 3.7 | 1.5 |

The prototype compiles under `#![forbid(unsafe_code)]` with the `fearless_simd` crate (MIT or Apache-2.0, no dependencies), at the same speed as a version with raw intrinsics.

## The floor

A chunk takes about 137,000 octave samples in volumes and 34,000 single-point octave samples today. With the pruning above, about 56,000 volume samples should remain. The noise row is the measured speed times that estimate; the other rows are estimates from operation counts, at 9.5 million instructions for each millisecond.

| Stage | AVX2 | AVX-512 | Basis |
|---|---|---|---|
| 3D noise | 0.23 ms | 0.09 ms | measured speed, estimated count |
| Climate, splines, surface level | 0.04 | 0.03 | estimate |
| Density arithmetic and interpolation | 0.06 | 0.04 | estimate, from the cell shares |
| Biome search | 0.09 | 0.09 | estimate: 3 searches a column at today's cost |
| Block biomes | 0.05 | 0.04 | estimate |
| Carvers | 0.10 | 0.10 | estimate, with cached tunnels |
| Aquifer | 0.15 to 0.25 | 0.12 to 0.20 | estimate, the least certain |
| Rule fill, palettes, heightmaps | 0.25 | 0.20 | estimate |
| **Total** | **about 1.1 ms** | **about 0.8 ms** | |

The scalar remainder (aquifer, rules, carvers) is about half of the total. Below about 0.8 ms, faster noise no longer helps.

## The plan, in order of value

The "after" column is a rough estimate of the running total on AVX2. Each step is its own pull request, keeps every reference chunk identical, and can ship alone.

| # | Step | After | Risk |
|---|---|---|---|
| 0 | Measure in the gate | 27 ms | low |
| 1 | Ore veins only where a vein is possible | 20 ms | low |
| 2 | Block state numbers, rules compiled once, reused buffers | 13 ms | low |
| 3 | Skip by bounds | 8 ms | medium |
| 4 | SIMD noise | 5.5 ms | medium |
| 5 | Decide by cell, interpolate only mixed cells | 3.5 ms | medium |
| 6 | Biomes by column, with a carver biome cache | 2.3 ms | low |
| 7 | Aquifer in batches | 1.8 ms | medium |
| 8 | Fill by runs, cached tunnels, share chunk edges | 1.1 to 1.5 ms | medium |

Steps 1 and 2 bring orewyn level with Java. Step 4 passes the minimum and step 6 the goal.

### 0. Measure in the gate

- A benchmark of the terrain step over a fixed set of chunks, with instructions, allocations and bytes for each chunk. Gate on instructions and allocations, which do not depend on the machine's load. Report the time.
- Keep the Java program in `crates/orewyn/reference/`, so that the ratio can be measured again. Its counterpart is the ignored test `terrain_time`, which fills the same chunks.

### 1. Ore veins on demand

`toggle` is interpolated between cell corners, so a cell whose corners all lie inside the threshold cannot hold a vein. Compute the toggle at the corners, skip those cells, and compute the ridges, richness and gap only for the blocks left. Blocks outside the vein heights need nothing.

### 2. Numbers instead of text, and no allocation

- `Block` becomes a small number: the registry's block state ID. Name tests become flags looked up by ID.
- Biomes become numbers in the same way.
- The rule tree is compiled once for each generator into a flat array. A chunk brings only its context.
- One reusable arena of buffers for each worker, reset for each chunk. Target: under 100 allocations a chunk, and under 2 MB of working memory for a worker.

### 3. Skip by bounds

The density graph already knows its operators. Give each node a lower and upper bound over a box of points, in the same graph:

- Noise is bounded by its amplitudes. A node that does not depend on Y has its exact range in the box. The other operators combine the ranges of their inputs.
- `range_choice`, `min`, `max`, `clamp` and `lerp` drop a branch that the bounds show cannot matter.
- For the final density, ask first whether the sign is already known. Only the sign counts above the aquifer. Elsewhere air needs the exact value, because the aquifer's pressure reads it.

This is a general rule on the graph, not a special case for the overworld, so data packs keep working and get the same benefit where their functions allow it.

Two traps:

- A layer of corners may be skipped only if every cell that touches it is decided. Keep one exact layer below the skipped sky.
- Round the bounds outwards, so that a float error can never drop a branch that matters.

### 4. SIMD noise

- For one octave, compute the Y part once for the volume, the hashes of a column as bytes, and the XZ part of the corner products as a table of 16 values for each corner. Then only the blend is left for each point.
- AVX-512 looks up all hashes of a column in one register. AVX2 uses ordinary table reads and keeps the hashes while the lattice Z stays the same. Neither uses gather instructions, which are slow on many Intel CPUs since the Downfall fix.
- Pick the version once at start. Keep the scalar code as the reference and the fallback, and as the path for other CPUs.
- **No fused multiply-add and no reordering**: both change the last bit. The compiler does not do either by itself.

Built as [ADR 0361](../adr/0361-noise-volumes-blend-rows-in-simd-lanes.md). It takes the terrain step from 6.32 to 5.52 billion instructions for 64 chunks and about 13% off its time, far less than the table above estimated: after step 3 few volume samples are left, many volumes are flat layers or a few points, and hashing each corner stays scalar. Most of the gain is in the scalar code (the Y part once a volume, `floor` without a call, gradients as floats). The kernel itself saves about a fifth of the volume pass, or 4% to 5% of the step. AVX2 reads ordinary tables for the hashes; AVX-512 does too, not the one-register lookup described above.

### 5. Decide by cell

Keep density at the cell corners. Fill a cell whose sign is known as a block of air or rock. Interpolate the rest, 32 points of a cell column at a time, and only the functions that the cell needs. The full-size density buffers go away: they are 384 KB each today.

Built as [ADR 0362](../adr/0362-density-is-kept-by-cell.md): bytes for each chunk went from 9.4 MB to 3.4 MB and instructions down by about a tenth. The interpolation of a cell is scalar.

### 6. Biomes by column

- Only `depth` changes along Y. In the biome table, `depth` has four different ranges. For each of the 16 columns, find the best entry for each range once, then pick for each height among those few.
- **Ties matter.** A prototype that broke ties by table order got 75 of 69,120 biomes wrong for one seed and 1 for another. On a tie, use the exact tree search.
- A flat scan of the table cost about 0.4 ms a chunk, so use the tree for the column search too.
- Cache the carver biome of each source chunk. It is found 289 times for each chunk today, and neighbours ask for the same ones.
- Skip the block biome jitter where all biomes around a position are equal. A fifth to two fifths of the sampled chunks have one biome.

Built as [ADR 0364](../adr/0364-biomes-of-a-column-are-searched-once.md), which also gives the tie rule: the biome before wins, as in vanilla. The search went from about 23 million instructions a chunk to about 4 million.

### 7. Aquifer in batches

- Compute the preliminary surface once on a grid, and share it with the surface rules and the neighbours.
- Compute the 12 centre distances with SIMD. Skip the barrier noise when the pressure is already decided.
- Ask the aquifer nothing above its top height, and nothing for rock.

Built as [ADR 0363](../adr/0363-compile-the-surface-rules-for-what-a-chunk-holds.md): the twelve centres are kept from block to block with a branchless choice of the nearest, and the sky is air without a lookup. Not built: the shared preliminary surface.

### 8. Fill by runs, and share between chunks

- Below the surface layers, the rules give the same answer for long runs. Evaluate a run once, except in the random layers of bedrock and deepslate and in cells with a vein. Write palettes directly.
- Simulate the tunnels of a source chunk once and keep their ellipsoids, instead of simulating them for up to 289 target chunks.
- Corner columns on a chunk edge are the same for both neighbours. Sharing them takes 25 columns down to about 18 for each chunk in a 4 by 4 batch, 28% less noise. Test first that the values are identical whatever the volume.

Of this, [ADR 0363](../adr/0363-compile-the-surface-rules-for-what-a-chunk-holds.md) built something else first: a chunk's rules are compiled without those of biomes it does not have. Runs, cached tunnels and shared edges are open.

## Memory and cores

- The 46 to 49 MB allocated for each chunk, about 38 times vanilla's, is the likeliest reason that orewyn scales worse: with 4 workers each chunk costs a worker about 60 ms instead of 30 to 45. Vanilla goes from about 13 to 17 ms of CPU. Step 2 removes most of it. This cause was not measured separately.
- Parallelism stays as it is: one job for each chunk, one generator for each worker, no shared locks. It improves wall time, not cost, so it does not count towards the targets.
- Caches shared by neighbours need a size limit, and must never change a result.

## Assessed and not chosen

| Idea | Why not |
|---|---|
| Generate Rust or machine code for the density functions | The graph runs one operator over many points, so its overhead is small once buffers are small. Data packs would need a compiler at run time. Look again if the operators exceed 20% of the time after step 5. |
| Fused multiply-add, or approximate noise | Changes blocks. |
| GPU | Exact floats are hard to guarantee across drivers, many hosts have none, and the scalar half stays. |
| Build only for newer CPUs (`x86-64-v3`) | Measured about 20% faster on PR 17's code for no work, but it drops older CPUs and gives little once step 4 picks the version at start. |
| Copy another project's code | The licences do not fit orewyn's MIT licence, see below. |

## Other projects

Read at their latest commits on 2026-12-22. Only the ideas are used.

- **C2ME** ([source](https://github.com/RelativityMC/C2ME-fabric)), for vanilla 26.4.1: compiles density functions to JVM code, has native noise for each instruction set, and an OpenCL module. LGPL-3.0, with parts all rights reserved. It shows that vectorised noise is a proven approach. Its speed was not measured here.
- **Pumpkin** ([source](https://github.com/Pumpkin-MC/Pumpkin)), a server in Rust: flat component graph with minimum and maximum values on its nodes, and pooled density buffers. A text search found no SIMD code of its own in its crates. GPL-3.0. Its speed was not measured here.

## The conversion to the chunk model

The figures above stop at the terrain's own buffer. A world also pays for the conversion of that buffer to the chunk model and for the heightmaps, in `VanillaOverworld::generate`. Measured with callgrind on 16 neighbouring chunks of seed 1, after step 2:

| For each chunk | Instructions | Share of the provider |
|---|---|---|
| Terrain step | 210 M | 68% |
| Conversion and heightmaps, one write for each block | 98 M | 32% |
| Conversion and heightmaps, a chunk section at a time ([ADR 0240](../adr/0240-the-provider-writes-a-chunk-section-at-a-time.md)) | 11 M | 5% |

- 11 M instructions are about 1.2 ms, so the conversion alone is still above the stretch target. Its rows in the floor table (0.05 ms for block biomes, part of 0.25 ms for the fill) hold only when the fill hands over state IDs in runs and the provider never visits a block by itself.
- Of the 11 M, about 1.6 M read the buffer one block at a time, 3 M build palettes and pack them, and 2 M find block biomes in chunks with more than one biome.
- The gate of the provider is `cargo test -p orewyn --test provider_cost`.

## How a step is accepted

1. Every terrain reference chunk is identical, with each instruction set: scalar, AVX2 and AVX-512.
2. A property test compares each SIMD kernel with the scalar code by bits, with random seeds, positions (also far from the origin, where the coordinates wrap) and volume sizes.
3. A test build computes what step 3 skips, and checks that it could not have changed a block.
4. Instructions and allocations for each chunk went down, and the new figures are in [performance](performance.md).

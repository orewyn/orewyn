# 0361. Noise volumes blend their rows in SIMD lanes

Status: proposed

## Context

Step 4 of [terrain generation speed](../design/terrain-generation-speed.md) (ADR 0149) vectorises the noise that fills a volume. The volume pass of Perlin and smeared Perlin noise took about a sixth of the instructions of the terrain step, and `f64::floor`, a call to libm, another part of it.

## Decision

- **The Y part is computed once a volume.** The lattice Y, the smeared Y and its blend weight of each row are the same for every column.
- **A row in each lane.** A column has one cell in X and Z, so its XZ dot products are a table of 16 values for each side of the cell. Each row looks up its eight corners by their hashes and blends them. The hashes are computed in scalar code.
- **AVX2 and AVX-512 only, through `fearless_simd`**, picked once. The table lookup is a permute called in `fearless_simd::kernel!`, which keeps the workspace free of `unsafe`. The portable byte swizzle is emulated with many instructions on AVX2.
- **The scalar code is the reference and the fallback**, for other CPUs and for volumes with fewer than 4 rows. A property test compares each kernel with it by bits, also where the coordinates wrap.
- **The same bits.** The kernel uses the operations of the scalar code in the same order, with no fused multiply-add.
- `math::floor` is a saturating cast and a comparison instead of a call. A property test compares it with `f64::floor` for any input.

## Consequences

- One dependency more, and two kernels from one source to test. AVX-512 is not available under valgrind, which therefore measures AVX2.
- On the volume pass alone, the kernel is 1.8 to 2 times as fast as the scalar code where each point is in another lattice cell. In the terrain step it saves about a fifth of the volume pass, about 4% to 5% of the step, because many volumes are too small to fill a vector.
- One lane for each column was tried first. It was faster on low octaves only, and did not pay where each row is in another cell, because loading the corners stayed scalar.
- Flat layers and single points stay scalar. Faster noise there needs a different kernel, or batches of points.

# 0362. Density is kept by cell, and only mixed cells are interpolated

Status: accepted

## Context

Step 5 of [terrain generation speed](../design/terrain-generation-speed.md), under [ADR 0149](0149-prune-by-bounds-then-vectorise-terrain-noise.md). The final density of a chunk was interpolated and combined block by block into a buffer of 384 KB for each function, although most cells are wholly rock or wholly gap.

## Decision

- The volume is split into cells of the size of the first `upscale` under the function, else 4 by 8 by 4. This is read from the graph, so a data pack with other sizes works the same way.
- Each cell is bounded first, an `upscale` by the samples around the cell. Above zero, it is rock and keeps no values. Not above zero and above the height where the aquifer reads only the sign, it is a gap and keeps none either. Structures add to the density, so a chunk near one keeps every value.
- Other cells run the pointwise operators and interpolations on the cell alone. A branch of `range_choice`, `min` or `max` that the bounds show cannot be taken is not run.
- What is not pointwise (noise, mostly) is still sampled once over the whole volume and read from there. The arithmetic and its order are those of the volume path, so the values are the same bit for bit. A test compares the two.

## Consequences

- A chunk allocates 3.4 MB, not 9.4 MB, and takes about a tenth fewer instructions. The time gain is smaller than the design's estimate, because the corner noise and the aquifer are what is left of the density step.
- Each operator now has a value in the volume path and in the cell path; both call the same function for one point.
- The samples under an `upscale` are still taken over every corner of the volume below the sky. Sampling them only where a cell needs them is the next gain.

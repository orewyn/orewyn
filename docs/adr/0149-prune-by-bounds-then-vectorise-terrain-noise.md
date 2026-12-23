# 0149. Prune terrain by bounds, then vectorise its noise

Status: proposed

## Context

The owner wants vanilla terrain in 1 ms a chunk or less, at least 2 times and preferably 5 times as efficient as Java. After ADR 0148 (PR 17) a chunk costs 26 to 40 ms of one core. Vanilla's own classes take about 12 to 14 ms for the same steps on the same machine. Noise is about 16% of orewyn's instructions, so faster noise alone is not enough. The measurements are in [terrain generation speed](../design/terrain-generation-speed.md).

## Decision

- **The target is CPU time on one core for the terrain step**: 6 ms minimum, 2.5 ms goal, 1 ms stretch. Features and light have their own budgets.
- **Remove waste first**: ore veins only where possible, block states as numbers, rules compiled once, reused buffers.
- **Prune by bounds.** Each node of the density graph gets a lower and upper bound over a box. A branch that cannot change a block is not computed. The rule is general, not written for the overworld.
- **Then vectorise.** Noise gets AVX2 and AVX-512 kernels through `fearless_simd`, picked at start, with the scalar code as fallback and reference. The workspace keeps `unsafe_code = "forbid"`.
- **Results stay bit for bit equal.** No fused multiply-add, no reordering, no approximation.
- **No code generation** for density functions, unless the operators still cost more than 20% after the pruning.

## Consequences

- The estimated floor is about 1.1 ms with AVX2 and 0.8 ms with AVX-512. The stretch target depends on the CPU and has little slack; the goal does not.
- Wrong bounds would change terrain silently. They round outwards, and a test build checks what was skipped.
- One new dependency, and up to three versions of each noise kernel to test.
- Data packs get the same speed-up only where their functions allow pruning.

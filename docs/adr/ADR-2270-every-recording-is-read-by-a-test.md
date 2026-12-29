# ADR-2270. The recorders make only what a test reads

## Context

Since the core stopped generating vanilla terrain ([ADR-0564](ADR-0564-the-core-does-not-generate-vanilla-terrain.md)), no test read the `structures` sets of `cargo xtask reference-chunks` or the `blend_input/` and `blended/` worlds of `cargo xtask reference-upgrades`. Of the `light` sets, a test read one seed in each dimension. The full recordings take hours ([ADR-0088](ADR-0088-the-reference-chunk-recorder.md)).

## Decision

A recorder makes only what a test in Orewyn reads. The `structures` set, its list of structure positions, and the blending worlds are removed. The `light` sets stay, and `reference_worlds::light` compares `vanilla:lighting` with every recorded seed of them.

## Consequences

A plugin that generates terrain records what it compares with itself, as `fallow:world-gen` does. A new test that needs structure or blending worlds adds its recorder back, from git history if that fits.

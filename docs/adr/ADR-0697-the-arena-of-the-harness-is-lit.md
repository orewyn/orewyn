# ADR-0697. The arena of the harness is lit

## Context

A world without a lighting provider has full sky light everywhere. In the arena of ADR-0417, no mob that needs the dark would then spawn, in a closed room or in deep water.

## Decision

A world of a scenario that has `vanilla:physics` also has `vanilla:lighting`, as the default world of an instance has.

## Consequences

- Mobs spawn by themselves in the arena as in vanilla, so a test of one mob may see others in a dark place that it builds.
- A run computes light, which costs time.

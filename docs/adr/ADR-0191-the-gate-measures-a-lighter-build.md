# ADR-0191. The bench gate measures a build without link-time optimisation

## Context

The gate compares orewyn with itself, so it does not need the shipped binary, and the release profile is slow to link.

## Decision

- The gate builds with the Cargo profile `gate`: the release profile without link-time optimisation and with 16 codegen units.
- `cargo xtask bench --gate` builds the benchmark tool and the instance in one Cargo call.
- Everything that gives a published number keeps the release build: `cargo xtask bench` and `cargo xtask compare`.
- `cargo xtask bench --accept` measures the gate section of the baseline on the gate's build.

## Consequences

The gate does not see a slowdown that only link-time optimisation causes or hides. `cargo xtask bench` and `cargo xtask compare` see it.

# 0285. The bench gate measures a lighter build

Status: accepted; the gate is run by hand since [ADR 0500](0500-performance-does-not-block-merges.md) (amends [ADR 0054](0054-the-instance-runs-as-a-child-process.md) and [ADR 0058](0058-the-bench-gate-in-the-commit-checks.md))

## Context

The bench gate was the longest single step of `cargo xtask check` after the tests: about 11 minutes from a clean checkout, 7 of them building with the release profile (thin link-time optimisation, one codegen unit). After a change to one crate, linking the instance again took over two minutes. The benchmark tool and the instance were also built by two Cargo calls with different features, so most crates they share compiled twice.

The gate does not need the shipped binary. It compares orewyn with itself: the class of each growth curve, the codecs, and the rise over a baseline with margins of 25% (allocations) and 200% (time and memory).

## Decision

- The gate builds with the Cargo profile `gate`: the release profile without link-time optimisation and with 16 codegen units.
- `cargo xtask bench --gate`, which `cargo xtask check` runs, builds the tool and the instance in one Cargo call.
- Everything that gives a published number keeps the release build: `cargo xtask bench` and `cargo xtask compare`.
- `cargo xtask bench --accept` measures the gate section of the baseline on the gate's build. The file has a new name, so a baseline of the old build is not compared with.

Measured on one 4-core cloud machine (Xeon 2.1 GHz), with the crates already downloaded:

| Build | From clean | After a change to `orewyn-kernel` |
|---|---|---|
| Release profile, two calls (before) | 473 s | 207 s (the instance alone) |
| `gate` profile, two calls | 380 s | 44 s (the instance alone) |
| `gate` profile, one call | 292 s | 47 s |

One gate run on each binary of the same commit passed all 30 scenarios. The median ratio of the unit costs, `gate` over release, was 1.00 for packets, bytes and allocations, 1.18 for the median tick time, 1.12 for its 99th percentile and 1.04 for CPU time.

## Consequences

- A push waits about 3 minutes less from clean, and almost as much less after a small change.
- A slowdown that only link-time optimisation causes or hides is not seen by the gate. `cargo xtask bench` and `cargo xtask compare` see it.
- Every machine accepts a new baseline once. Until then the gate checks the curve classes and the codecs, and says so.
- A full run with `--accept` builds the instance twice.

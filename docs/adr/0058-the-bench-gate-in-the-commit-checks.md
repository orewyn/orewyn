# 0058. The bench gate in the commit checks

Status: superseded in part by [ADR 0490](0490-performance-does-not-block-merges.md): `cargo xtask check` no longer runs the gate (amends [ADR 0014](0014-pre-commit-checks-instead-of-ci.md)); the build it measures is in [ADR 0285](0285-the-gate-measures-a-lighter-build.md)

## Context

The roadmap asked for a growth-curve gate in CI. The owner replaced CI with commit checks.

## Decision

- `cargo xtask check` runs `bench gate` after the tests. `--fast` skips it, as it skips the tests. `cargo xtask bench` runs the full sizes by hand.
- The gate fails on a curve above its expected class in two of three fits, on a counter unit cost over its margin, on a time or memory unit cost over its margin against the baseline of the same machine, and on a packet that does not decode or encode again to the same bytes.
- An exponent between two bands ("unclear") votes for the lower class. The windows of the gate are short, so a time, CPU or memory fit is noisy and its exponent can land near 1.6 for a linear cost; the counters (packets, bytes, allocations) are exact, never unclear, and catch real growth. A first run that finds a curve above its class repeats three times and the majority decides.
- A run that is invalid because the swarm is the bottleneck is reported as invalid and does not count as a pass or a fail.
- A run in which the instance trapped a plugin is invalid for the same reason. Without this, a plugin that passed the wall-clock hard deadline on a busy machine was disabled, and the run measured it as free: the quadratic curve test then saw no growth.
- The test of the curve check (quadratic work fails the gate) makes its plugin's output grow with the square of the rows and asserts on `alloc-bytes`. A time curve depends on the speed of the machine: work that was long enough to show in it passed the hard deadline on a slow one.
- A run keeps no plugin cache. A shared cache made only the first run after a plugin rebuild compile; that run is the baseline, so the cost above it came out negative and no curve was found.
- The gate takes at most 90 seconds on the owner's machine, excluding the build. It uses `gate-sizes` and short runs. If the budget cannot be met, the work stops and reports options; the gate does not move out of the check on its own.

## Consequences

Every full check takes longer. A change that makes a curve worse cannot be committed without a reviewed change of `bench/curves.toml`.

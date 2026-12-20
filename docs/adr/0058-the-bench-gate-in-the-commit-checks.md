# 0058. The bench gate in the commit checks

Status: accepted (amends [ADR 0014](0014-pre-commit-checks-instead-of-ci.md))

## Context

The roadmap asked for a growth-curve gate in CI. The owner replaced CI with commit checks.

## Decision

- `cargo xtask check` runs `bench gate` after the tests. `--fast` skips it, as it skips the tests. `cargo xtask bench` runs the full sizes by hand.
- The gate fails on a curve above its expected class in two of three fits, on a counter unit cost over its margin, on a time or memory unit cost over its margin against the baseline of the same machine, and on a packet that does not decode or encode again to the same bytes.
- A run that is invalid because the swarm is the bottleneck is reported as invalid and does not count as a pass or a fail.
- The gate takes at most 90 seconds on the owner's machine, excluding the build. It uses `gate-sizes` and short runs. If the budget cannot be met, the work stops and reports options; the gate does not move out of the check on its own.

## Consequences

Every full check takes longer. A change that makes a curve worse cannot be committed without a reviewed change of `bench/curves.toml`.

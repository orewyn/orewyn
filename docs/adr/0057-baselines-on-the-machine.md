# 0057. Baselines on the machine, not in git

Status: accepted (the gate section holds the costs of the gate's build, [ADR 0285](0285-the-gate-measures-a-lighter-build.md))

## Context

Times depend on the machine. A committed baseline would fail on every other machine, or hide rises on a faster one.

## Decision

- A baseline is a JSON file in `target/orewyn-bench/baselines/`, named by a fingerprint of the machine (CPU model, core count, memory, operating system). It is not committed.
- `cargo xtask bench --accept` writes it from a full run, with the commit it ran on. The gate never updates it, so small rises cannot add up unseen.
- With no baseline, the gate checks only the curve classes and the codecs, and says that it has no baseline.
- Packet and byte unit costs fail at a 2% rise, allocation counts at 25%, time and memory at 200%. The margins are in `bench/curves.toml`, per metric kind, with a per-scenario override. The first plan was 2% for every counter and 15% for time and memory; on a shared 4-core machine, identical runs of the gate's short windows differed by up to 170% in time and memory and by 10% in allocations, so the gate failed on an unchanged commit. The 99th percentile of tick time is not checked for a rise (its curve is). A rise also has to move the total at the largest size by more than a floor (0.05 ms, 4 MiB, 2,000 allocations or 256 KiB allocated). Tighten the margins when the windows get longer.

## Consequences

Every developer accepts a baseline on their machine. A changed machine has no baseline until accepted again.

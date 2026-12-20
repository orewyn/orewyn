# 0057. Baselines on the machine, not in git

Status: accepted

## Context

Times depend on the machine. A committed baseline would fail on every other machine, or hide rises on a faster one.

## Decision

- A baseline is a JSON file in `target/loam-bench/baselines/`, named by a fingerprint of the machine (CPU model, core count, memory, operating system). It is not committed.
- `cargo xtask bench --accept` writes it from a full run, with the commit it ran on. The gate never updates it, so small rises cannot add up unseen.
- With no baseline, the gate checks only the curve classes and the codecs, and says that it has no baseline.
- Counter unit costs fail at a 2% rise, time and memory at 15%. The margins are in `bench/curves.toml`, per metric kind, with a per-scenario override.

## Consequences

Every developer accepts a baseline on their machine. A changed machine has no baseline until accepted again.

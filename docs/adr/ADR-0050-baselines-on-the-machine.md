# ADR-0050. Keep baselines on the machine

## Context

Times depend on the machine, so a committed baseline would fail on other machines or hide rises on a faster one.

## Decision

- A baseline is a JSON file in `target/orewyn-bench/baselines/`, named by a fingerprint of the machine (CPU model, core count, memory, operating system), and is not committed.
- `cargo xtask bench --accept` writes it from a full run, with its commit. The gate never updates it, so small rises cannot add up unseen.
- With no baseline, the gate checks only the curve classes and the codecs, and says so.
- Packet and byte unit costs fail at a 2% rise, allocation counts at 25%, time and memory at 200%. The margins are in `bench/curves.toml`, per metric kind, with per-scenario overrides. The wide margins come from the noise of short windows on shared machines. The 99th percentile of tick time is checked for its curve but not for a rise. A rise must also move the total at the largest size by more than a floor (0.05 ms, 4 MiB, 2,000 allocations or 256 KiB allocated).

## Consequences

Every developer accepts a baseline on their machine, and again after the machine changes.

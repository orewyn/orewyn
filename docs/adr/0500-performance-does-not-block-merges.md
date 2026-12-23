# 0500. Performance does not block merges

Status: accepted (changes [ADR 0058](0058-the-bench-gate-in-the-commit-checks.md) and [ADR 0360](0360-check-what-changed-and-watch-main.md))

## Context

`cargo xtask check` ran the bench gate. The gate measures time and memory on a shared machine, so its verdict depends on the machine as well as on the code, and a failure made main red and paused every merge. The owner decided that merges to main have a rule for tests and behaviour, and none for performance.

## Decision

- `cargo xtask check`, with or without `--changed`, runs no benchmark. Neither do the git hooks. So a measurement never makes main red.
- The gate, the full suite and the comparison with vanilla stay, and run by hand: `cargo xtask bench --gate`, `cargo xtask bench`, `cargo xtask compare`.
- Tests stay as they are, including those of the benchmark tool and the tests that assert exact costs, such as allocated bytes. They give the same result on every machine or test what the tool does.
- The goal that Loam is at least 2x as efficient as the Java server, striving for 5x, is unchanged.

## Consequences

- Merges and the full check no longer wait for, or fail on, a measurement.
- A worse growth curve or a higher unit cost can reach main unnoticed until someone runs the benchmarks.
- The gate also decoded and encoded again every packet of every scenario. The swarm test with the codec check (`crates/loam-server/tests/it/swarm.rs`) still does that for its own load.

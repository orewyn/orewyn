# ADR-0208. Performance does not block merges

## Context

A benchmark of time and memory on a shared machine depends on the machine as much as on the code.

## Decision

- `cargo xtask check`, with or without `--changed`, runs no benchmark, and neither do the git hooks. So a measurement never makes main red.
- The gate, the full suite and the comparison with vanilla run by hand: `cargo xtask bench --gate`, `cargo xtask bench`, `cargo xtask compare`.
- Tests, including those that assert exact costs such as allocated bytes, stay in the check.
- The goal that orewyn is at least 2x as efficient as the Java server, striving for 5x, holds.

## Consequences

A worse growth curve or a higher unit cost can reach main unnoticed until someone runs the benchmarks.

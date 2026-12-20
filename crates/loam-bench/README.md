# loam-bench

The benchmark tool of Loam: a swarm of simulated players drives a real instance over the real protocol, and the tool reports how the cost of each stressor grows with its size.

- Scenarios (`bench/scenarios/`), behaviours (`bench/behaviours/`) and the expected growth classes (`bench/curves.toml`) are committed data files.
- It knows Java packets only through `loam-testclient` ([ADR 0053](../../docs/adr/0053-the-loam-bench-crate-layout.md)); `cargo xtask check` proves that it has no direct dependency on `loam-protocol`.
- Guide: [docs/guides/benchmarks.md](../../docs/guides/benchmarks.md).

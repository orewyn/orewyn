<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../../../../../docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="../../../../../docs/brand/orewyn-wordmark-on-light.svg" width="160">
</picture>

# orewyn-bench

The benchmark tool of orewyn: a swarm of simulated players drives a real instance over the real protocol, and the tool reports how the cost of each stressor grows with its size.

- Scenarios (`bench/scenarios/`), behaviours (`bench/behaviours/`) and the expected growth classes (`bench/curves.toml`) are committed data files.
- It knows Java packets only through `orewyn::tools::testclient` ([ADR 0053](../../../../../docs/adr/0053-the-orewyn-bench-crate-layout.md)); `cargo xtask check` proves that it has no direct dependency on `orewyn::protocol`.
- Guide: [docs/guides/benchmarks.md](../../../../../docs/guides/benchmarks.md).
- `compare` runs orewyn and the vanilla server side by side and holds the ratios in `bench/compare.toml` ([ADR 0189](../../../../../docs/adr/0189-comparing-with-the-vanilla-server.md)).

Since 0.0.6: the `move` step has `spread` (blocks between the homes of neighbouring players, so that each is in a region of its own), and a scenario's `instance.extra` adds TOML tables (`[tick]`, `[regions]`) to the instance config. Scenarios `core:regions-w1` to `-w8`, `core:region-overhead-*`, `core:region-map-*`, `core:region-merge-split` and `core:region-calls` measure regions.

# Performance and stressors

There is no target scale. The goal is to know how cost grows with each stressor (linear, quadratic, logarithmic) and to keep each curve as flat as possible.

| Stressor | Expected growth | How the design keeps it low |
|---|---|---|
| Players (connections) | Linear | I/O threads. One encoding for each variant. |
| Loaded chunks | Linear (memory) | Paletted sections. Warm chunks kept as compressed packets. |
| Entities and mobs | Linear | Batched plugin calls. AI tick rate decreases with distance from players. |
| Entity tracking (who sees whom) | Quadratic if naive; goal: near linear | Spatial grid |
| Pathfinding | Linear in requests; each request grows with its search area | Native service, path cache, limit for each tick |
| Redstone | Linear in active components | Parity mode: vanilla order. Performance mode: signal graph. |
| Events | Linear in events × subscribed handlers | Subscription filters in the host. Batches. |
| Plugins | Linear | Batched calls. Time budget for each plugin. |
| World generation | Linear in new chunks | Fixed share of each tick. Pre-generation. |
| CPU cores | Near-linear speedup while regions do not interact | Region scope. Tick phases. |

Unit costs. These are estimates. The benchmarks replace them with measurements.

| Unit | Estimated cost |
|---|---|
| Hot chunk (simulated), memory | 60–80 KB |
| Warm chunk (visible only), memory, for each variant | about 10 KB |
| Mob tick, CPU | about 5 µs |
| New chunk generation, CPU | 2–10 ms |

Example: 10,000 mobs at about 5 µs each use one full 50 ms tick on one core.

Memory rules:

- Use paletted sections. Keep a uniform section as one value.
- Keep light data only where it is not trivial.
- Do not make one object for each block. Keep components in dense arrays.
- Set a memory quota for each plugin.

CPU rules:

- Give world generation a fixed part of each tick. Use SIMD for noise. Recommend pre-generation.
- Call each plugin once per tick with a batch, not once for each entity.
- Tick mob AI less often far from players. Cache paths. Limit pathfinding work in each tick.
- Use event-driven redstone: a signal graph, not recursive block updates.
- Batch light updates.
- Track entities with a spatial grid.
- Compress with libdeflate. Reuse cached chunk packets.
- Encode each update once for each online variant.
- Set a time budget for each plugin. Work that can wait stops when the tick budget ends.
- Keep the core free of global locks on world data. Keep atomics off hot paths. Use a per-thread allocator (mimalloc).

Benchmarks, on each commit:

- Core, in isolation: each stressor alone (connections, packets, chunks sent, events, plugin calls).
- Each plugin, in isolation, against its own stressors.
- One small integrated benchmark: all first-party foundations together.
- Example clusters: a survival example and a minigame example.
- Each benchmark runs at several sizes. The result is a growth curve for each stressor.
- Load comes from the custom benchmark tool: simulated players on the platform's own codecs. The tool also tests the codecs.
- Record milliseconds per tick (median and 99th percentile), CPU and memory.
- The build fails if a growth curve gets worse (for example, linear becomes quadratic), or if a unit cost rises more than a set margin.

In 0.0.1 only codec and compression benchmarks exist (criterion, no target).

## The benchmark tool (0.0.5)

`loam-bench` implements the plan above for the stressors that exist at 0.0.4. See [the guide](../guides/benchmarks.md) and [the format reference](../reference/bench.md).

- A swarm of simulated players (one async task each, on the test client's codecs) runs scripted behaviours against the real `loam-server` binary as a child process, so the CPU and memory of the swarm are not the instance's. The schedule of every player is a pure function of scenario, seed, size and index; a run whose swarm falls behind its schedule (median slip over 5 ms, p99 over 25 ms) is invalid.
- A scenario is one stressor at several sizes. The tool fits `log(cost) = a + b·log(size)` to the marginal cost (minus the idle instance) of each metric: `b < 0.3` constant or logarithmic, `0.7..1.3` linear, `>= 1.7` quadratic ([ADR 0056](../adr/0056-curve-fitting-and-classes.md)).
- Metrics: tick time (median, p99), CPU time and peak memory of the child, packets and bytes, allocations (counting allocator, `metrics` feature), join and status latency.
- The gate runs in `cargo xtask check` ([ADR 0058](../adr/0058-the-bench-gate-in-the-commit-checks.md)) against `bench/curves.toml` and a baseline kept on the machine ([ADR 0057](../adr/0057-baselines-on-the-machine.md)). The 0.0.5 report lists the measured curves and unit costs.

## Measurements in 0.0.2

Measured on a 4-core cloud container, release (bench) profile. Run them with `cargo bench -p loam-kernel`, `cargo bench -p loam-host` (after `cargo xtask plugins`) and `cargo bench -p loam-server`.

| What | Result |
|---|---|
| Pack one query, 1 row | 57 ns |
| Pack one query, 100 rows | 647 ns (6.5 ns per row) |
| Pack one query, 10,000 rows | 61.5 µs (6.2 ns per row); the cost per row is 0.95x that at 100 rows, so it is linear |
| One empty contract call, native provider | about 2 ns |
| One empty contract call, WebAssembly provider | about 182 ns |
| Server list ping, 0 plugins | median 21.8 ms, p95 40.8 ms |
| Server list ping, 1 plugin | median 21.8 ms, p95 40.8 ms |
| Server list ping, 10 plugins | median 22.4 ms, p95 41.8 ms |

The ping time is mostly the wait for the next tick (0 to 50 ms, [ADR 0030](../adr/0030-status-event-path.md)); the plugin calls add under a millisecond. Pings that arrive in step with the tick take about 50 ms.

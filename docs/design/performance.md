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

Unit costs. These are estimates for stressors that do not exist yet (chunks, mobs, generation). The costs of the stressors that exist are measured and listed in [Measured unit costs](#measured-unit-costs-005).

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
- The gate runs in `cargo xtask check` ([ADR 0058](../adr/0058-the-bench-gate-in-the-commit-checks.md)) against `bench/curves.toml` and a baseline kept on the machine ([ADR 0057](../adr/0057-baselines-on-the-machine.md)). The measured unit costs are in the next section.

## Measured unit costs (0.0.5)

Measured with `cargo xtask bench --accept` on an Intel Xeon 2.30 GHz, 4 cores, 15 GiB, Linux, bench profile with the `metrics` feature, one instance at a time, the swarm and the instance on the same machine. A unit cost is the slope through the origin of the marginal cost (minus the idle instance) against size, so a fixed cost does not count. The CPU and tick figures are for 20 TPS and hold for this machine only; the packet, byte and allocation counts are exact and hold everywhere. The fitted class of every metric is printed by `cargo xtask bench` and kept as JSON in `target/loam-bench/reports/`; the classes that the gate holds are in `bench/curves.toml`.

| Scenario | One unit | Tick time (median) | CPU per tick | Memory | Out per unit | Allocations per unit |
|---|---|---|---|---|---|---|
| `core:connections` | a player who joins and stays | 2.7 ns | 7 ns | 42 KiB | 47 packets, 22.3 KB | 543 (4.8 MB allocated) |
| `core:login-churn` | a player who logs in and out | 2.5 µs | 89 µs | 146 KiB | 228 packets, 108 KB | 2,972 |
| `core:status` | one server list ping | 17 µs | 75 µs | 134 KiB | 2 packets, 175 B | 105 |
| `core:inbound-packets` | one serverbound play packet | below noise | 1.2 µs | 0.4 KiB | none | 0.9 |
| `core:events` | one status event with a handler | 100 µs | 163 µs | 263 KiB | 175 B | 481 |
| `core:events` with the inspector | the same, inspector on | 333 µs | 365 µs | 308 KiB | 175 B | 587 |
| `core:handlers` | one handler of one event (WebAssembly) | 56 µs | 53 µs | | | 39,592 |
| `core:decisions` | one decision in one event | 61 µs | 59 µs | | | 39,592 |
| `core:plugin-calls` | one plugin called each tick | 9 µs | 7.5 µs | 308 KiB | none | 3,701 |
| `core:login-events` | one login through the event pipeline | 10 µs | 119 µs | 268 KiB | 229 packets | 3,946 |
| `core:query-rows` | one row in a query | 63 ns | 0.3 µs | | | |
| `core:worlds` | one world | 0.35 µs | below noise | 34 KiB | 46 B | 313 (87 KB allocated) |
| `example:status` | one ping with the example plugin | 113 µs | 206 µs | 258 KiB | 2.2 KB | 385 |

What the first measurements say:

- `core:events` is the most expensive path per unit: about 100 µs of tick time for one status request with one handler, which is 0.2 % of a tick, so the 256 status requests of one tick take about half of it. The inspector costs about 3.3 times as much. The status queue (256) fills at size 256 requests in one tick, which the answers then show as default entries ([ADR 0029](../adr/0029-tick-loop-and-channels.md)).
- `core:worlds` allocates quadratically: `alloc-bytes` has exponent 1.96 against the number of persistent worlds (87 KB for each world at 32 worlds). The cause is not found yet; it only shows at start-up and in the allocation counter, not in tick time.
- The swarm, not the instance, is the limit above 512 simultaneous players on 4 cores: the runs at 1,024 are invalid (p99 schedule slip 26.7 ms against the limit of 25 ms).
- The `metrics` feature costs nothing that this tool can see: one `core:connections` run of 256 players, five repeats, twice, with and without the feature: CPU per tick 1.06 ms with against 1.13 ms without, tick median 30.6 µs with against 27.5 µs without, join latency 11.32 ms against 11.26 ms.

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

## Measurements in 0.0.7

`cargo bench -p loam-host --bench reload` (after `cargo xtask plugins`), release profile, the same 4-core container. The pause is the time of the tick that applies a reload minus the time of a plain tick. It includes saving the old copy, starting and restoring the new one, and the swap.

| What | Result |
|---|---|
| Reload pause, 1 KiB of plugin state | 0.3 ms |
| Reload pause, 1 MiB of plugin state | 1.7 ms |
| Reload pause, 15 MiB of plugin state | 29 ms |
| Component migration, 1 row | 0.4 ms |
| Component migration, 100 rows | 0.4 ms |
| Component migration, 10,000 rows | 1.0 ms |
| Start of 10 plugins, cold compilation cache | 419 ms |
| Start of 10 plugins, warm cache | 7 ms |
| Periodic save every tick, 1 KiB / 1 MiB / 15 MiB of state | +0.03 / +0.19 / +3.5 ms a tick |

- The pause is linear in the size of the state, about 1.9 ms for each MiB. A state near `state-max-mib` (16) is over the default `budget-ms` (25), so that reload is rolled back; raise `budget-ms` (below 50, a tick) or keep the state small.
- The migration runs once for all rows of a component. 10,000 rows of 4 bytes cost 1 ms, so it is far from the budget. `ponytail:` split large migrations across ticks if a benchmark ever shows otherwise.
- The cold start compiles one distinct package once; the ten test packages share one component, so the warm figure shows the cost of deserialising only. A real set of ten different plugins costs ten compiles when cold.
- A periodic save every `save-interval-ticks` (default 100) adds the figures above to one tick in a hundred.
- The growth-curve gate (`bench/curves.toml`) does not hold these yet. They are measured by hand with the bench above and recorded here. See the milestone report.

## Worlds (0.1.0)

Two scenarios run a world whose generator is `example:flat`, a WebAssembly plugin, with view distance 4 (81 chunks for each player): `world:join-burst` (players join at once and share their chunks) and `world:explore` (each player flies along x in a lane of its own, a block each tick, so every one asks for new chunks all the time). `world:save` is not here: a world has no way to change a chunk until block changes come (0.1.x), so nothing is dirty to save; the save path has unit tests with a mock store ([ADR 0115](../adr/0115-chunk-loading-tickets-and-pool-jobs.md)).

Measured on a 4-core Xeon at 2.3 GHz, sizes 1 to 64, one repeat (`cargo run --profile bench -p loam-bench -- run world:explore --sizes 1,4,16,64 --repeats 1`):

| Unit cost | Value | Where it comes from |
|---|---|---|
| Bytes to the client for a joining player (81 chunks, light, heightmaps) | about 44,500 bytes, so about 550 bytes a chunk for a flat chunk | `world:join-burst`, `bytes-out` |
| Packets to the client for a joining player | 143 to 147 | `world:join-burst`, `packets-out` |
| CPU for each player who joins | about 0.02 ms for each tick of the run, and 5.3 µs of tick time for each player | `world:join-burst` |
| Memory for each player who joins | about 290 KiB | `world:join-burst`, `peak-rss-kib` |
| Packets, bytes out while flying | about 170 packets and 39,000 bytes for each player over the 80 ticks | `world:explore` |

Curves: every counter is linear in the players in both scenarios. The median tick of `world:explore` grows faster than linearly (exponent 1.6 at 1 to 64 players, up to 3.7 at the gate sizes 2 to 8). `example:flat` has one copy, so the pool jobs of a wave wait on it one at a time, and the kernel's wave budget does not hide that. Whether the wait is the whole cause has not been measured; the expected class of that one metric is `quadratic` in `bench/curves.toml` so that the gate catches growth beyond what is seen. The fix is one copy of the generator for each pool worker ([ADR 0131](../adr/0131-webassembly-generators-and-the-chunk-model-in-the-sdk.md)).

### `vanilla:overworld` (0.1.0)

Measured on the same 4-core machine, one core unless said, release build, seed 1, with `cargo test --release -p loam-vanilla-gen chunk_cost -- --ignored --nocapture` and `cargo test --release -p loam-server --test vanilla_world light_cost -- --ignored --nocapture`:

| Unit cost | Value |
|---|---|
| Terrain, surface, carvers and biomes for one chunk (one step to `carvers`), neighbouring chunks | about 40 ms (35 to 50 ms from run to run); about 290 ms before [ADR 0148](../adr/0148-density-functions-are-one-shared-graph.md) |
| The same on 4 workers | about 15 ms a chunk of wall time (80 ms before) |
| First chunk of a worker, with its generator built | about 100 ms (600 ms before) |
| Where the time goes | the density volume and its columns 10 ms, rule fill 9 ms, rule set-up with the preliminary surface 8 ms, the noise biome grids 2 ms, carving mask 2 ms. The vanilla fill alone takes about 6 ms, so the 0.1.0 target is not met yet |
| Light for one chunk of generated terrain (3 by 3 chunks read) | about 4 ms |
| Spawn search (climate search, then the walk over generated chunks) | a few chunks, so about 1 s |

The vanilla server on the same machine, JIT warm, one core, with the 26.4.1 `ChunkTerrainBuilder` filling a chunk with the density, the aquifer, the two ore veins and stone only (no surface rules, biomes, carvers or light): about 6 ms a chunk (42 ms for the first round). That is a lower bound for vanilla's own work, and Loam's number covers more, so the comparison is not exact. It shows the gap that matters: **`vanilla:overworld` is far above the target "no slower than vanilla per chunk on one core"**, about 30 times the vanilla fill. The cost is in the density functions: Loam's `sample_volume` takes 1.3 µs a point and vanilla's batch path about 60 ns. The provider and the server add little. The first thing to do is an evaluator that works on flat arrays with the 2D caches that vanilla's `NoiseChunk` keeps (`ponytail:` the tree is walked for each point today); then the biome grids (climate functions of 4 by 96 by 4 quarts for 9 chunks) can share the same evaluator. Not measured: save time for each chunk, and the vanilla server's time for the whole `noise` to `carvers` status.

## Against the vanilla server

The target is to be at least 2x more efficient than the vanilla Java server, and 5x is what to strive for. `cargo xtask compare` measures it ([guide](../guides/benchmarks.md#compare-with-the-vanilla-server), [ADR 0189](../adr/0189-comparing-with-the-vanilla-server.md)).

Measured on a 4-core Xeon at 2.3 GHz with 15 GiB, medians of 3 rounds, Java 25 with a 2 GiB heap limit, view distance 8, the server on 3 cores and the players on 1. Both make `vanilla:overworld` terrain without features. A ratio is vanilla divided by Loam, so above 1 Loam is better.

| What | Vanilla | Loam | Ratio |
|---|---|---|---|
| Start, empty world | 8.7 s | 0.27 s | 32x |
| Start, saved world | 7.5 s | 0.25 s | 30x |
| Peak memory | 827 MiB | 250 MiB | 3.3x |
| Idle CPU, 9 players | 89 ms/s | 41 ms/s | 2.2x |
| 99th percentile tick, 9 idle players | 2.8 ms | 1.3 ms | 2.1x |
| Median tick, 9 idle players | 1.5 ms | 0.82 ms | 1.8x |
| Join a made world | 0.91 s | 0.78 s | 1.2x |
| CPU for each new chunk, at join | 47 ms | 79 ms | 0.60x |
| Join an empty world, whole view | 5.5 s | 9.3 s | 0.60x |
| Catch up after flying 512 blocks | 6.8 s | 11.5 s | 0.59x |
| CPU for each new chunk, in flight | 29 ms | 71 ms | 0.41x |

- **Chunk generation misses the target:** Loam uses 1.7 to 2.5 times vanilla's CPU for a chunk, so it must get 3.3 to 5 times faster to reach 2x. Everything that waits for new chunks is behind with it. Before the shared density graph ([ADR 0148](../adr/0148-density-functions-are-one-shared-graph.md)) the same ratios were 0.07x to 0.14x. The costs that are left are under [`vanilla:overworld`](#vanillaoverworld-010).
- Start time, memory and idle cost are over the target or near it, but they compare a server that does less: Loam has no entities, block ticks or features yet. Expect these ratios to fall as those land.
- The CPU figures are of the whole process, so vanilla's include the JIT compiler and the garbage collector.

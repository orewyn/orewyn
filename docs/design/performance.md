# Performance and stressors

There is no target scale. The goal is to know how cost grows with each stressor (linear, quadratic, logarithmic) and to keep each curve as flat as possible.

| Stressor | Expected growth | How the design keeps it low |
|---|---|---|
| Players (connections) | Linear | I/O threads. One encoding for each variant. |
| Loaded chunks | Linear (memory) | Paletted sections. Chunks that nothing uses are held packed, not yet built ([ADR-0537](../adr/ADR-0537-a-chunk-nobody-uses-is-held-packed.md)). |
| Entities and mobs | Linear | Batched plugin calls. AI tick rate decreases with distance from players. |
| Entity tracking (who sees whom) | Quadratic if naive; goal: near linear | Spatial grid |
| Pathfinding | Linear in requests; each request grows with its search area | Native service, path cache, limit for each tick |
| Redstone | Linear in active components | Parity mode: vanilla order. Performance mode: signal graph. |
| Events | Linear in events × subscribed handlers | Subscription filters in the host. Batches. |
| Plugins | Linear | Batched calls. Time budget for each plugin. Lanes run beside the tick on threads of their own, and waking one costs a tick some microseconds for each lane with a call. |
| World generation | Linear in new chunks | Fixed share of each tick. Pre-generation. |
| CPU cores | Near-linear speedup while regions do not interact | Regions. Tick phases. |

Unit costs. These are estimates for stressors that do not exist yet (chunks, mobs, generation). The costs of the stressors that exist are measured and listed in [Measured unit costs](#measured-unit-costs).

| Unit | Estimated cost |
|---|---|
| Hot chunk (simulated), memory | 60–80 KB (a lit overworld chunk with no entities keeps 24 KB, [measured](#memory)) |
| Warm chunk (beyond the simulation distance and unused), memory | about 3 KB packed, and its frame of about 3 KB for each variant ([ADR-0537](../adr/ADR-0537-a-chunk-nobody-uses-is-held-packed.md)) |
| Decorated chunk held packed, memory | at most 9 KB more than the data that stays typed ([ADR-3367](../adr/ADR-3367-decorated-chunks-are-held-packed-when-they-leave.md)) |
| Mob tick, CPU | about 5 µs |
| New chunk generation, CPU | 2–10 ms |

Example: 10,000 mobs at about 5 µs each use one full 50 ms tick on one core.

Memory rules:

- Use paletted sections. Keep a uniform section as one value.
- Keep light data only where it is not trivial.
- Do not make one object for each block. Keep components in dense arrays.
- Set a memory quota for each plugin.
- Read data that depends only on the vanilla files once for the process, share it between worlds and workers, and store it in the form that is used. Read a report with a typed deserialiser, never as a JSON tree of the whole file ([ADR-0186](../adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
- Keep a chunk packed: no palette entry that nothing uses.
- A memory figure that matters has a budget in `crates/orewyn/tests/memory_cost.rs`, counted by the allocator.

CPU rules:

- Give world generation a fixed part of each tick. Use SIMD for noise. Recommend pre-generation.
- Call each plugin once per tick with a batch, not once for each entity.
- Tick mob AI less often far from players. Cache paths. Limit pathfinding work in each tick.
- Use event-driven redstone: a signal graph, not recursive block updates.
- Batch light updates.
- Track entities with a spatial grid.
- Compress with libdeflate ([ADR-0115](../adr/ADR-0115-libdeflate-and-batched-writes.md)). Reuse cached chunk packets.
- Write what one tick sends a client in one write ([ADR-2909](../adr/ADR-2909-a-tick-s-packets-leave-in-one-write.md)).
- Encode each update once for each online variant ([ADR-2940](../adr/ADR-2940-a-change-is-encoded-once.md)).
- Set a time budget for each plugin. Work that can wait stops when the tick budget ends.
- Keep the core free of global locks on world data. Keep atomics off hot paths. Use the system allocator: mimalloc saved no CPU and took about 60 % more memory ([ADR-0118](../adr/ADR-0118-ticks-cost-what-changed.md)).
- Work that repeats each tick looks at what changed, never at everything that is loaded. A thread with nothing to do sleeps ([ADR-0118](../adr/ADR-0118-ticks-cost-what-changed.md)).

## Benchmarks

- A part of Orewyn that matters for speed has a criterion benchmark (`cargo bench -p orewyn`), and a memory or allocation figure that matters has a test that gates it.
- A whole running instance is measured with [gauge](https://github.com/orewyn/gauge), which lives outside this repository. No check or merge depends on it.
- Numbers on this page that name a `core:`, `world:` or `test:` scenario, or `orewyn-bench`, came from the benchmark tool that Orewyn had before gauge. The last commit with it is [`ae82cda`](https://github.com/orewyn/orewyn/tree/ae82cdab6fd28c9d359c7c0eb28dc6e2001c9782). They explain design decisions and are not measured again here.

## How long a change takes to show

Two players join a running creative instance, one breaks blocks, and the time until the other sees them gone is measured. On an idle instance, release build, 4 cores: median 0.6 ms, 95th percentile 0.8 ms; before actions applied between ticks, 25.1 ms and 48.3 ms ([ADR-0582](../adr/ADR-0582-actions-apply-when-they-arrive.md)).

## What a join costs the other clients of its thread

`cargo bench -p orewyn --features testclient --bench join_stall`: the instance runs with one I/O thread, and one player pings it while another joins a flat world at view distance 16. On 4 cores, three runs of five joins each:

| Round trip of a ping | Before | After |
|---|---|---|
| Median | 0.18 ms | 0.17 to 0.18 ms |
| 99th percentile | 2.34 to 2.42 ms | 1.25 to 1.39 ms |

After, the connection yields between the chunk frames that it builds ([ADR-3574](../adr/ADR-3574-a-batch-yields-between-the-frames-it-builds.md)).

## The view that plugins read

Publishing a view ([ADR-0578](../adr/ADR-0578-plugins-read-a-published-view.md)) copies one pointer for each table, and nothing when no table changed. A change marks its table and names the player whose progress changed ([ADR-3776](../adr/ADR-3776-a-change-marks-what-a-view-has-to-take.md)), so a publication with nothing to do is one read: `cargo bench -p orewyn-kernel --bench views` measures 2.2 ns with 1 player and with 200 (4-core x86-64 cloud machine). A change after a publication copies the path to it in a persistent map, and a changed chunk that a view holds is copied once: the clone shares its parts, and a write copies only the part that it changes ([ADR-3243](../adr/ADR-3243-a-chunk-clone-shares-its-parts.md)). `memory_cost` holds what one block change allocates in a chunk with eight sections of a dozen states, heightmaps, light, 16 block entities and 4 KB of `opaque`:

| One block change in a chunk that a reader holds | Before | After | Budget |
|---|---|---|---|
| Below the top block of its column | 54,952 bytes | 3,656 bytes | 4 KB |
| With four new heightmaps | — | 5,768 bytes | 6 KB |

[Gauge](https://github.com/orewyn/gauge)'s `block_churn` behaviour measures block changes of players (it takes the place of `world:block-edit`): 200 players in a flat world, each placing or breaking a block every 250 ms, 60 s measured, median of 3 runs, release build, 4 cores, with the players on the same machine.

| | Before | After |
|---|---|---|
| CPU time, user and system | 71.2 s | 71.2 s |
| Tick duration, 99th percentile | 30 ms | 30 ms |
| Block acknowledgement, median and 99th percentile | 5.3 ms, 35 ms | 5.4 ms, 35 ms |
| Resident memory | 200 MB | 194 MB |

The runs differ by more than the two builds do. A chunk of a flat world holds little to copy, so this shows no cost of the sharing and no gain from it.

A kept view costs the tick a count of its chunks every 20 ticks.

## Finding who answers for a block

The kernel asks who answers for a block state, and what the state is, at least 13 times for each block that is set, and with every tick of a block. A world reads this once for each state, when it is made and when a reload replaces providers, and keeps two bytes for each state: the place of its facts among the few that differ. A lookup compares no name (`cargo bench -p orewyn-kernel`, 4 cores, 28,000 states and one provider):

| One lookup | Before | After |
|---|---|---|
| The provider of a state | 5.5 ns | 2.3 ns |
| Its traits | 10.1 ns | 2.2 ns |

[`block_edit`](#block-writes), median of 5 runs of each build, the two taking turns, on 4 shared cores. It takes the place of `world:block-edit`:

| For each changed block | Before | After |
|---|---|---|
| Time | 2.39 µs | 2.35 µs |
| Allocations and bytes | 1.24, 524 | 1.24, 524 |

The runs of one build differ by up to 0.25 µs, so this shows no clear gain: the lookups are a small part of a block write.

[Gauge](https://github.com/orewyn/gauge)'s `block_churn` behaviour, as above but measured on 4 cores on another day, so compare the columns and not the two tables: 200 players, each placing or breaking a block every 250 ms, 60 s measured, median of 3 runs.

| | Before | After |
|---|---|---|
| CPU time, user and system | 76.4 s | 72.7 s |
| Tick duration, 99th percentile | 30 ms | 30 ms |
| Block acknowledgement, median and 99th percentile | 5.3 ms, 33 ms | 3.8 ms, 29 ms |
| Resident memory under load | 206 MB | 213 MB |

An idle instance holds the same memory before and after. The 7 MB under load showed in all three runs and is not explained: the tables of a world are under 100 KB.

## Measured unit costs

Measured on an Intel Xeon 2.30 GHz, 4 cores, 15 GiB, Linux, with the `metrics` feature, one instance at a time, the simulated players and the instance on the same machine. A unit cost is the slope through the origin of the marginal cost (minus the idle instance) against size, so a fixed cost does not count. The CPU and tick figures are for 20 TPS and hold for this machine only; the packet, byte and allocation counts are exact and hold everywhere.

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
| `core:worlds` | one world | 0.35 µs | below noise | 34 KiB | 46 B | 313 (22.5 KB allocated) |
| `test:status` | one ping with the status plugin | 113 µs | 206 µs | 258 KiB | 2.2 KB | 385 |

What the first measurements say:

- `core:events` is the most expensive path per unit: about 100 µs of tick time for one status request with one handler, which is 0.2 % of a tick, so the 256 status requests of one tick take about half of it. The inspector costs about 3.3 times as much. The status queue (256) fills at size 256 requests in one tick, which the answers then show as default entries ([ADR-0027](../adr/ADR-0027-tick-loop-and-channels.md)).
- `core:worlds` reported quadratic `alloc-bytes` (exponent 1.96). It was a step, not a curve: the join packet names every world, so between 16 and 32 worlds it passed the compression threshold, and each compressed packet allocated a new 353 KB zlib compressor. The compressors are now made once. At 8, 16, 32 and 64 worlds with 8 players, `alloc-bytes` is linear (exponent 1.01, 22.5 KB for each world), and a whole run of the idle instance allocates 55.8 MB instead of 91.2 MB. The other allocated-byte figures in this table are from before this change and are now too high.
- The swarm, not the instance, is the limit above 512 simultaneous players on 4 cores: the runs at 1,024 are invalid (p99 schedule slip 26.7 ms against the limit of 25 ms).
- The `metrics` feature costs nothing that the tool could see: one `core:connections` run of 256 players, five repeats, twice, with and without the feature: CPU per tick 1.06 ms with against 1.13 ms without, tick median 30.6 µs with against 27.5 µs without, join latency 11.32 ms against 11.26 ms.

## Measurements: instance plugins

Measured on a 4-core cloud container, release (bench) profile. Run them with `cargo bench -p orewyn`, `cargo bench -p orewyn` (after `cargo xtask plugins`) and `cargo bench -p orewyn`.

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

The ping time is mostly the wait for the next tick (0 to 50 ms); the plugin calls add under a millisecond. Pings that arrive in step with the tick take about 50 ms.

## Measurements: world plugins

Measured late, on a 4-core Xeon at 2.8 GHz with 15 GiB, Linux, bench profile. Other builds and tests ran on the machine (load average 2 to 3), so the times are rough: take the order of magnitude and the shape, not the last digit.

| What | Result | How to run it |
|---|---|---|
| One contract call to a WebAssembly provider | 204 to 246 ns (5 runs); 520 ns before [static types](../adr/ADR-0313-calls-have-static-types.md) (1 run, same machine) | `cargo bench -p orewyn --bench calls` |
| One `host:worlds/read.player-count` of a plugin | 66 to 89 ns, no allocation in the host | the same |
| World move, from the plugin's `move-player` to the respawn command in the player's queue, 50 ms tick | median 80 to 160 µs, p95 about 300 µs (one run 800 µs) | the same |

- The kernel calls a plugin only when it hears the tick, or has an event or a message. A query alone costs no call ([ADR-1990](../adr/ADR-1990-the-tick-is-an-event.md)).
- The two call rows are from a 4-core cloud machine, not the Xeon of the other rows.
- A move is applied at the end of the tick of the call, so the latency is the rest of that tick. The edge's encoding and the socket are not measured.

## Measurements: hot reload

`cargo bench -p orewyn --bench reload` (after `cargo xtask plugins`), release profile, the same 4-core container. The pause is the time of the tick that applies a reload minus the time of a plain tick. It includes saving the old copy, starting and restoring the new one, and the swap.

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
| Start of 8 different packages, cold cache, one core (as before) | 5.5 s |
| Start of 8 different packages, cold cache, four cores | 1.8 s |
| Periodic save every tick, 1 KiB / 1 MiB / 15 MiB of state | +0.03 / +0.19 / +3.5 ms a tick |

- The pause is linear in the size of the state, about 1.9 ms for each MiB. A state near `state-max-mib` (16) is over the default `budget-ms` (25), so that reload is rolled back; raise `budget-ms` (below 50, a tick) or keep the state small.
- The migration runs once for all rows of a component. 10,000 rows of 4 bytes cost 1 ms, so it is far from the budget. `ponytail:` split large migrations across ticks if a benchmark ever shows otherwise.
- The ten plugins are one component with ten manifests, so they are ten packages to compile when cold. The row of 8 different packages is newer and from another 4-core machine than the rows above it: the medians of five runs, one core with `taskset -c 0` ([ADR-2995](../adr/ADR-2995-packages-compile-at-the-same-time.md)).
- A periodic save every `save-interval-ticks` (default 100) adds the figures above to one tick in a hundred.
- One large package compiles on all cores ([ADR-2780](../adr/ADR-2780-packages-compile-on-a-pool-of-their-own.md)). `fallow.wasm` (5.4 MB) on a 4-core cloud machine: 7.8 s at a start on one core (`taskset -c 0`), 2.5 s on four. At a reload it compiles on two threads in 4.1 s; the instance, with no player online, kept 20 ticks a second, no tick took over 1 ms, and the tick thread waited 0 ms for a core.
- These are measured by hand with the bench above and recorded here. See the milestone report.

## Framing, compression and encryption

`cargo bench -p orewyn`, the same 4-core Xeon, level 6. Before is flate2 with a new encoder for each frame; after is libdeflate with one compressor for each thread ([ADR-0115](../adr/ADR-0115-libdeflate-and-batched-writes.md)).

| What | Before | After |
|---|---|---|
| Frame and compress 1 KiB | 28.4 µs | 11.5 µs |
| Frame and compress 16 KiB | 402 µs (39 MiB/s) | 88.5 µs (177 MiB/s) |
| Frame and compress 256 KiB | 5.85 ms | 1.23 ms |
| Decompress 1 KiB / 16 KiB / 256 KiB | 5.5 µs / 18.5 µs / 268 µs | 1.9 µs / 10.6 µs / 96.8 µs |
| 64 frames of 300 bytes into one buffer | not possible | 455 µs (7.1 µs a frame) |
| AES/CFB8, either direction | 64 MiB/s | the same: the floor of the cipher with AES-NI |

Open, measured but not fixed here:

- The edge builds and compresses a chunk packet for each player who gets the chunk (`states/chunks.rs`, `chunk_wire::level_chunk`), and writes each packet on its own. Over loopback, a batch of 64 chunk-like packets of 12 kB costs 4.2 ms that way, 3.3 ms queued with one flush, and 0.29 ms when each frame is built once and queued with `Connection::queue_encoded`. The rule "reuse cached chunk packets" above is not implemented yet.
- `Io::send` allocates a vector for each packet, and `frame::decode` copies each inbound frame into a vector.

### One packet from each player each tick

`core:walkers`: players who walk in the void world, one position packet each tick, no plugin. Measured from `/proc` over 25 s with 400 players, by thread, on the same 4-core machine with the swarm beside the instance:

| For each player and tick | User | System |
|---|---|---|
| Network threads | 4.6 µs | 5.0 µs |
| Tick thread | 1.8 µs | 0 |

What the 9.6 µs of the network threads are, and what is not there:

- One `read` for each packet and no call that finds nothing: 23,807 `recvfrom` for 24,000 packets in 3 s, with 487 `epoll_wait` and 699 `futex`. A cold read of 30 bytes from one of 400 sockets costs 1.7 µs here on its own; the rest of the system time is the kernel's work for the wake-up and the acknowledgement on loopback.
- The play loop runs about 5,000 instructions for each packet (callgrind): 1,070 in the read with its timer, 850 in the `select!` itself, 250 for the keep-alive interval, 200 to tell the kernel, 160 to decode. That is about 1 µs of work in 4.6 µs of user time, so the time is cache misses on the state of each connection, touched once every 50 ms beside a swarm on the same cores, and not the amount of code.
- The play state no longer makes a timer for each read: the config requires `keep-alive-timeout-ms` above `keep-alive-interval-ms`, so the keep-alive tick restarted that timer before it could fire. The tick now checks the silence itself. One wake-up also handles every packet that has arrived, up to 32. Back to back this took the network threads from 9.85 µs to 9.55 µs, which is within a few percent and is all that trimming the loop can give.
- The floor of this design is one wake-up and one `read` for each packet, and it stays: [other ways to read](#other-ways-to-read) cost less for each packet, but not enough of what a player costs.

For scale: 400 walking players cost 4 ms of CPU for each tick, 8 % of one core. In a world, making and compressing chunk packets costs far more ([above](#framing-compression-and-encryption)).

These numbers are from before players saw each other. In later runs of the same load they did, and each got about 20 packets a tick, so those do not show the inbound cost alone. [Other ways to read](#other-ways-to-read) measures that with players 1,000 blocks apart.

The registry and tag packets of the configuration state are the same bytes for every player. They were encoded and compressed again at each login, about 5.4 million instructions in the same profile. They are now framed once when the instance starts and sent in one write (`Io::send_framed` on `Connection::queue_encoded`, [ADR-0115](../adr/ADR-0115-libdeflate-and-batched-writes.md)). `core:login-churn`, three repeats, before and after:

| For each player who logs in and out | Before | After |
|---|---|---|
| CPU for each tick | 61 µs | 17 µs |
| Allocated | 970 kB, 972 allocations | 368 kB, 801 allocations |
| Bytes to the client | 107,050 | 107,050 |

#### Other ways to read

The question was whether to read all clients in one sweep for each tick, or with io_uring. Two measurements on a 4-core Xeon at 2.3 GHz, with the clients beside the server, give the CPU of the network threads.

The read paths alone, in a test program with 4 threads: each frames and decodes a 27-byte position packet and hands it on, and does nothing else. The clients are spread over the tick. The range is two runs.

| For each packet | 400 clients | 1,000 clients |
|---|---|---|
| A Tokio task for each connection, as now | 8.8 to 9.1 µs | 6.9 to 7.2 µs |
| One sweep each tick over the sockets that `epoll` names | 4.2 to 4.6 µs | 4.0 to 4.4 µs |
| One sweep each tick over all sockets | 4.1 to 4.4 µs | 3.8 µs |
| io_uring, multishot receive, taken once each tick | 1.5 to 1.7 µs | 0.8 to 0.9 µs |

The instance with 400 walking players, and a prototype in which each connection's task waits for one signal every 50 ms and then reads what has arrived. The first row is two runs, the others one run each. Players who are apart are still sent 4 packets a tick, so their rows are not the inbound cost alone:

| For each player and tick | Network threads, now | Network threads, prototype | Tick thread, now |
|---|---|---|---|
| Players apart, clients spread over the tick | 13.8 and 15.1 µs | 11.6 and 11.7 µs | 18 to 19 µs |
| Players apart, all clients in step | 9.1 µs | not measured | 16 µs |
| Players who see each other, spread over the tick | 47.6 µs | 42.1 µs | 38 µs |
| Players who see each other, in step | 41.1 µs | 43.6 µs | 36 µs |

- A sweep still makes one `read` for each client and tick, so it saves only the wake-up: 4.5 µs for each packet at best. That is at most 1.5x on the network threads of players who are apart, and 5 % of the 86 µs that a player costs where players see each other. The prototype, which keeps the tasks, gets 1.2x.
- io_uring would save about 7 µs, going by the test program: 8 % of the same 86 µs. Tokio uses it for files only, and only with an unstable flag, so it needs `unsafe` code or a second runtime, and the Tokio path beside it for other platforms.
- What a player is sent costs about 33 µs of the 47.6 µs, so that is where the network threads can get cheaper.
- Real clients are not in step. When all simulated players send at the same moment, one wake-up of a thread finds many sockets ready, and the inbound cost looks a third lower than it is.

The edge keeps its design ([ADR-2685](../adr/ADR-2685-the-edge-reads-each-connection-in-its-own-task.md)).

## The link between instances

`cargo bench -p orewyn-net --bench link`: two ends on loopback with mTLS, 100,000 messages sent in a burst, CPU time of both ends. Measured once on a cloud virtual machine, before and after queued messages were joined into writes of one TLS record.

| Message | Messages/s | CPU for a message | TLS records for a message |
|---|---|---|---|
| 64 B, one write for each part | 167,000 | 13.0 µs | 2.00 |
| 64 B, joined | 0.9 to 1.1 million | 1.8 to 2.3 µs | 0.025 |
| 16 KiB, one write for each part | 52,000 | 39 µs | 2.00 |
| 16 KiB, joined | 45,000 to 53,000 | 36 to 42 µs | 1.01 |

## Worlds

`vanilla:overworld`, `vanilla:nether` and `vanilla:end` left the core ([ADR-0564](../adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)). What this page says about them is what was measured before; terrain generation is now the plugin `fallow:world-gen`.

Four scenarios ran a world. `world:join-burst` (players join at once and share their chunks) and `world:explore` (each player flew along x in a lane of its own, a block each tick, so every one asked for new chunks all the time) used `test:flat`, a WebAssembly plugin, with view distance 4 (81 chunks for each player). `world:explore-vanilla` was the same flight on `vanilla:overworld`. `world:save` saved a world with changed chunks ([below](#saving)).

Measured on a 4-core Xeon at 2.3 GHz, sizes 1 to 64, one repeat:

| Unit cost | Value | Where it comes from |
|---|---|---|
| Bytes to the client for a joining player (81 chunks, light, heightmaps) | about 44,500 bytes, so about 550 bytes a chunk for a flat chunk | `world:join-burst`, `bytes-out` |
| Packets to the client for a joining player | 143 to 147 | `world:join-burst`, `packets-out` |
| CPU for each player who joins | about 0.02 ms for each tick of the run, and 5.3 µs of tick time for each player | `world:join-burst` |
| Memory for each player who joins | about 290 KiB | `world:join-burst`, `peak-rss-kib` |
| Packets, bytes out while flying | about 170 packets and 39,000 bytes for each player over the 80 ticks | `world:explore` |

Every metric grew linearly with the players in both `test:flat` scenarios.

Each pool worker has its own copy of the generator since [ADR-0201](../adr/ADR-0201-a-generator-copy-for-each-worker.md). On the same 4-core machine, `world:explore` at 1 to 64 players, one repeat, before and after:

| Unit cost for each player | One copy | A copy for each worker |
|---|---|---|
| Median tick | 0.33 ms | 0.13 ms |
| 99th percentile tick | 0.51 ms | 0.17 ms |
| CPU for each tick | 0.45 ms | 0.33 ms |

On `vanilla:overworld`, chunks are generated and lit beside the ticks since [ADR-0550](../adr/ADR-0550-chunks-are-made-beside-the-ticks.md), and no tick waits for one. `world:explore-vanilla` on a 4-core machine, `gate` profile, one repeat, with the tick of an empty world (0.26 ms, 0.34 ms at the 99th percentile) included:

| Players | Median tick before | Median tick after | 99th percentile before | 99th percentile after |
|---|---|---|---|---|
| 1 | 1.02 ms | 0.93 ms | 435 ms | 1.74 ms |
| 8 | 214 ms | 2.28 ms | 1,087 ms | 10.9 ms |
| 16 | 33 ms | 2.31 ms | 562 ms | 10.5 ms |
| 32 | 1,269 ms | 3.35 ms | 1,269 ms | 8.9 ms |

One flying player adds 0.7 ms to the median tick and 1.4 ms to the 99th percentile. The time to join falls from 87 to 55 ms with 1 player and from 949 to 79 ms with 8.

Generation speed shows when the players ask for more than the machine makes. The same flight at view distance 8, until every chunk that was asked for is there; both sides send the same bytes to within 3%. The figure is the time for the 5th to the 90th percent of the CPU work, the median of three runs:

| Players | Before | After | Faster |
|---|---|---|---|
| 4 | 13.2 s | 7.4 s | 1.8 times |
| 8 | 19.3 s | 11.6 s | 1.7 times |

The process used about 2 of the 4 cores before and 3.4 to 3.7 after, with the simulated players on the same cores, so generation has what the machine gives. More steps in the queue of each thread (4 in place of 2) did not make it faster. Terrain speed is what is left ([`vanilla:overworld`](#vanillaoverworld)).

### Plugin generators

What Orewyn and WebAssembly add to a chunk of `fallow:world-gen`. Release build on a 4-core cloud x86-64 machine, one generation thread, 32 by 32 chunks, about 16 ms of CPU for each chunk in all:

| Part | CPU for each chunk |
|---|---|
| Epoch checks, compared with a build without them | about 1.4 ms |
| Encoding, decoding and copying at the boundary, both sides | about 0.7 ms |
| Bounds checks | none expected: guard pages do the check |

The epoch checks stay, and the time of the generator's own code belongs to the plugin ([ADR-3318](../adr/ADR-3318-a-generators-own-time-belongs-to-its-plugin.md)). Two ways to compile the plugin better saved too little to keep, 10 runs each on another machine:

| Change | CPU for each chunk, before and after | Cost |
|---|---|---|
| Inlining in Cranelift | 13.41 ms, 13.33 ms | A start takes about 3.9 s, not 2.0 s |
| `wasm-opt -O3` on the core module | 13.39 ms, 13.13 ms | `cargo orewyn build` would need binaryen |

### Decoration while players fly

Measured on 2027-01-01 at `a219230` with the Fallow world generator (`f0d0460`) and [gauge](https://github.com/orewyn/gauge): 25 players of the `explore` scenario, without its search, 60 s of warm-up and 90 s measured. Release build, 4 shared cores, with the players on the same machine. The time of the 4 chunk threads is from `/proc/<pid>/task/<tid>/schedstat`. The second column is the same build with the throttle of [ADR-3309](../adr/ADR-3309-late-ticks-run-fewer-chunk-steps-at-once.md) switched off in the source for the measurement.

| Chunk threads | As built | Without the throttle |
|---|---|---|
| Running | 60% | 74% |
| Ready, waiting for a core | 11% | 23% |
| Idle | 29% | 3% |
| Chunks sent each second | 217 to 284, three runs | 317, one run |
| Time between ticks, median | 52 ms | 76 ms |

The idle time comes from the throttle, which leaves cores to late ticks. The order of the writing steps is not the cause: a temporary counter found no step ready for an idle thread in 1% of its samples during the backlog, and in 8% without the throttle. Steps of strips that a moving view adds wait only for the chunks whose writes overlap their own. On this machine the chunk threads have no core to spare, so more chunks each second take cheaper steps or a cheaper tick.

### Saving

`world:save` keeps `size` chunks of an `test:flat` world changed and saves every 20 ticks as Anvil ([ADR-0202](../adr/ADR-0202-the-world-save-scenario.md)). Measured on the same machine, 64 to 1,024 changed chunks, three repeats:

| Unit cost for each changed chunk and save | Value |
|---|---|
| Time of the tick that saves (99th percentile) | 0.38 ms |
| Allocations, allocated bytes | about 1,050, 800 KB |

These figures are from before two changes. A save now shares the chunk and writes its NBT from the model ([ADR-2924](../adr/ADR-2924-a-save-shares-the-chunk-and-streams-its-nbt.md)): the storage makes 26 allocations of 9.6 KB for a flat chunk, held by `crates/orewyn-anvil/tests/save_alloc.rs`. The periodic save and the save of a chunk that leaves also run beside the ticks, on one writer thread for each world ([ADR-2953](../adr/ADR-2953-chunks-are-saved-beside-the-ticks.md)), so the tick only shares the changed chunks with that thread. `world:save` has not been run again.

What the tick pays for a save, measured in the kernel alone with a storage that keeps chunks in memory, 30 saves of every loaded chunk, release build:

| Changed chunks | On the tick (median) | Beside the ticks (median) |
|---|---|---|
| 225 | 0.31 ms | 0.05 ms |
| 841 | 1.20 ms | 0.25 ms |
| 1,521 | 2.02 ms | 0.39 ms |

That is about 0.3 µs of tick time for each changed chunk. A tick can still wait for a disk: a chunk that changed again while it left memory is written on the tick.

### Loading

The kernel takes in finished steps and reads between ticks too ([ADR-2777](../adr/ADR-2777-chunk-steps-are-taken-in-between-ticks.md)), so a chain of steps does not wait a tick for each one. From a `forceload` to the tick that reports the last chunk, with `fallow:world-gen` and vanilla lighting on a 4-core x86-64 cloud machine, release builds, median of 20:

| Request | One tick for each step | Between ticks too |
|---|---|---|
| One lone far chunk | 609 ms | 305 ms |
| 17 chunks beside a loaded 17 by 17 area (a new row at view distance 8) | 439 ms | 190 ms |

Most of what is left is the generation itself: a lone chunk needs the carvers of 81 chunks.

A tick does not read stored chunks. It asks for those that entered memory, nearest to a player first, in batches of 16 on the chunk threads, and the end of a later tick applies the batches that are read, in chunk position order ([ADR-3231](../adr/ADR-3231-stored-chunks-load-beside-the-ticks.md)). A read that meets a write of the same region file waits on its own thread.

One player joins a world that the vanilla server made and saved, read by `vanilla:anvil` with no generator. Release build without link-time optimisation, 4 shared cores, three runs each, from the tick histogram of the metrics endpoint over the 6 seconds after the bot of [gauge](https://github.com/orewyn/gauge) connects (about 120 ticks). "Before" is `main` without this change:

| View distance, chunks | Ticks over 10 ms, before | Longest tick, before | Ticks over 10 ms, after | Longest tick, after |
|---|---|---|---|---|
| 8, 289 | 1 | 100–250 ms | 0 to 1 | under 20 ms |
| 16, 1,089 | 1 to 2 | 250–500 ms | 6 to 7 | under 50 ms |

At view distance 16 the 99th percentile of the ticks that apply chunks is still over 10 ms.

Most of each of those ticks was not loading but random ticks, which read a block for every pick. Since [ADR-3284](../adr/ADR-3284-random-picks-test-a-bit-before-they-read-a-block.md) they test a bit first: about 9 ms of a tick became about 3.5 ms. The same join, on a 4-core x86-64 cloud machine, release builds without link-time optimisation, with the default simulation distance of 10. "No saved entities" is the world with its `entities/` folders removed; the world as saved holds about 280 mobs. The 120 ticks after the client connects:

| World | View distance | Ticks over 10 ms, before | Ticks over 10 ms, after | 99th percentile, before | 99th percentile, after |
|---|---|---|---|---|---|
| No saved entities, 2 runs | 16 | 117 and 119 | 0 and 0 | 14 ms | 8 to 9 ms |
| No saved entities, 2 runs | 8 | 116 and 120 | 0 and 0 | 14 to 15 ms | 8 ms |
| About 280 mobs, 3 runs | 16 | 120 | 118 to 120 | 22 to 37 ms | 17 ms |
| About 280 mobs, 3 runs | 8 | 120 | 115 to 120 | 18 to 22 ms | 15 to 17 ms |

All chunks were sent 15 to 16 seconds after the join, before and after, at both view distances. With the mobs, the ticks are as long before as after the chunks have loaded: what is over 10 ms is the steady cost of the mobs and their drops, not the join.

Since then the kernel asks for less in each tick: the blocks that entities are in are read through a view that keeps the last chunk section, the size of an entity type is found once, and crowding keeps one list of cells. The same join on a 4-core x86-64 cloud machine, release builds without link-time optimisation, 5 runs each, with 284 saved mobs that no plugin runs ([ADR-1536](../adr/ADR-1536-plugins-alone-run-the-mobs.md)):

| Ticks after the client logs in | Median tick, before | Median tick, after | 99th percentile, before | 99th percentile, after | Ticks over 10 ms, before | Ticks over 10 ms, after |
|---|---|---|---|---|---|---|
| 121 to 720 | 6.6 to 7.0 ms | 6.2 to 6.4 ms | 8.2 to 9.0 ms | 7.8 to 8.3 ms | 0 to 2 of 600 | 0 to 1 of 600 |
| 1 to 120 | 6.8 to 7.5 ms | 6.2 to 6.6 ms | 26 to 35 ms | 26 to 33 ms | 5 to 6 of 120 | 5 to 6 of 120 |

The slow ticks right after a join are there without any saved entity too (4 to 5 of 120): they are the first scheduled block ticks and the first sight of the chunks, not the mobs.

Two costs of those ticks are gone since: a chunk's `InhabitedTime` is found without reading the rest of its saved NBT, and a copy of a chunk shares its saved scheduled ticks. Measured on a slower 4-core x86-64 cloud machine, release builds without link-time optimisation, 5 joins each, on a world that vanilla saved with ticks frozen, right after `forceload`. The 120 ticks after the client logs in, medians of the 5 runs:

| | 99th percentile | Ticks over 10 ms | Longest `inhabited` step | Longest `tick_view` step |
|---|---|---|---|---|
| Before | 16.5 ms | 87 | 1.2 ms | 2.5 ms |
| After | 13.9 ms | 61 | under 0.1 ms | 1.1 ms |

The median tick of that world is about 10 ms there, so the count over 10 ms swings widely between runs (33 to 97 after). The target of at most 1 of the 120 is not met.

Stored chunks are inflated with libdeflate into a buffer of each thread, not with a streaming decoder into a vector that grows ([ADR-3932](../adr/ADR-3932-stored-chunks-are-read-with-libdeflate.md)). For 1025 full chunks around a plains village of seed 1 that vanilla 26.4.1 saved (49 KB of NBT each), one thread of a 4-core 2.1 GHz Xeon, best of 30 runs: 71 µs a chunk before, 41 µs after.

### CPU and memory of the tick

What [ADR-0118](../adr/ADR-0118-ticks-cost-what-changed.md) and typed contract calls changed. Release build with the system allocator, 4 cores, 20 TPS, view distance 10, `test:flat` where the row says world, one run of 200 to 240 ticks each. CPU is of the whole process for each 50 ms tick; memory is the peak.

| Load | CPU before | CPU after | Memory before | Memory after |
|---|---|---|---|---|
| A world, no players | 1.8 ms | 0.1 ms | 104 MB | 56 MB |
| A world, 100 players who stand still | 10 ms | 0.25 ms | 135 MB | 77 MB |
| A world, 100 players who walk together | 24.5 ms | 17.1 ms | 142 MB | 83 MB |
| 100 players who move, one query plugin, no world | 3.9 ms | 1.1 ms | 34 MB | 34 MB |

The walking row was measured with the `metrics` feature, and both sides sent the same bytes. What is left of it is making, compressing and sending chunk packets.

### A player who crosses a chunk border

A crossing moves the tickets of one viewer. A chunk of the old view with no step left to take is not in the queue, so the distance to its nearest viewer is not worked out. With all chunks finished, one crossing in `orewyn-kernel` (release without LTO, 4-core Xeon, median of 200; the other players stand in distinct chunks nearby):

| View distance | 1 player | 200 players before | 200 players after |
|---|---|---|---|
| 8 | 0.041 ms | 0.237 ms | 0.048 ms |
| 16 | 0.171 ms | 0.693 ms | 0.181 ms |

### Containers that the tick reads

A hopper reads containers in every tick in which it is not cooling down. Reading the saved bytes of a chest against taking its kept contents ([ADR-1518](../adr/ADR-1518-containers-are-decoded-once.md): a comparison of the bytes and a clone), release build, 4-core x86-64 cloud machine, mean of 100,000 reads:

| Stacks | Bytes | Decoded each time | Kept |
|---|---|---|---|
| 0 | 37 | 0.37 µs | 0.01 µs |
| 5 | 252 | 3.3 µs | 0.12 µs |
| 27 | 1,198 | 17 µs | 0.68 µs |

100 empty hoppers under 100 empty chests used 217 ms of CPU in 10 s before and 206 ms after, whole process, one run each, which is within what one run can tell apart.

### The start of an instance

One void world, no plugin, release build of 4a4ef3d, 4-core x86-64 cloud machine, files in the page cache. The instance listens after 703 ms (median of nine starts) and uses 700 ms of processor time, so it runs on one thread. The instructions up to the start of the plugin host, under callgrind (5.27 G in all; the rows do not overlap):

| Part of the start | Instructions | Share |
|---|---|---|
| `BlockRegistry::from_report`, twice | 1.47 G | 28 % |
| `StateRegistry::load`, twice | 1.51 G | 29 % |
| Items and recipes (`item_data::load`) | 0.45 G | 9 % |
| Advancements | 0.32 G | 6 % |
| Tags and recipe files (`Content::load`) | 0.19 G | 4 % |
| The rest: behaviour, light and shape reports, registries, tables made from tags | 1.33 G | 25 % |

The block registry is the first table in that file. Release builds of 22d8a27 without and with it, the same start on the same kind of machine, measured the same way (under callgrind the start ends at the plugin host, which valgrind cannot map the memory for):

| | From `blocks.json` | From `prepared.bin` |
|---|---|---|
| Instructions of the block registry (`read_blocks`) | 727 M | 36 M |
| Instructions up to the start of the plugin host | 3.74 G | 3.05 G |
| Time until the instance listens (median of nine starts) | 569 ms | 505 ms |

The advancement files are the second table, kept as compact JSON text. Release builds of 7b53319 without and with it, the same start on another 4-core x86-64 cloud machine, both with the block registry in the file. A second start opens no advancement file (1,919 before).

| | From the JSON files | From `prepared.bin` |
|---|---|---|
| Instructions of the advancements (`advancements::load`) | 321 M | 264 M |
| Of that, taking the files and tags (`advancements::source`) | 170 M | 113 M |
| Instructions up to the start of the plugin host | 2.80 G | 2.75 G |
| Time until the instance listens (median of 15 starts, three sittings) | 408 to 424 ms | 386 to 404 ms |

Of the 113 M that are left, 56 M read the section, nearly all of it the SHA-256 in software, because valgrind hides the SHA instructions of the processor. 51 M resolve the tags, as before.

What items, paintings and villager trades take from the data is the third table ([issue 2984](https://github.com/orewyn/orewyn/issues/2984)). Release builds of 8cb53b0 without and with it, the same start on another 4-core x86-64 cloud machine, both with the earlier tables in the file. For the item data, a second start opens no item report, trade, song, instrument or painting file, and no enchantment. The loot tables still read the item reports.

| | From the JSON files | From `prepared.bin` |
|---|---|---|
| Instructions of the items and recipes (`item_data::load`) | 246 M | 167 M |
| Of that, building the recipes, which stays | 84 M | 83 M |
| Of that, the picks of `behaviour.json`, which stay | 47 M | 47 M |
| Instructions up to the start of the plugin host | 3.16 G | 3.08 G |
| Time until the instance listens (median of 15 starts, three sittings) | 329 to 341 ms | 316 to 320 ms |

What the blocks and items take from `reports/behaviour.json`, `reports/light.json` and `reports/collision.json` is in the file too ([issue 2982](https://github.com/orewyn/orewyn/issues/2982)), each report in a section of its own and the picks in a fourth. Release builds of db31b6c without and with it, the same start on another 4-core x86-64 cloud machine, both with the earlier tables in the file. A second start opens none of the three reports.

| | From the JSON files | From `prepared.bin` |
|---|---|---|
| Instructions of the block rules (`first_party::behaviour`) | 1.40 G | 1.19 G |
| Of that, the three reports (`Data`, or reading them and `Data`) | 406 M | 191 M |
| Instructions of the items and recipes (`item_data::load`) | 85 M | 44 M |
| Instructions up to the start of the plugin host | 2.57 G | 2.23 G |
| Time until the instance listens (median of nine starts, three sittings each) | 343 to 377 ms | 316 to 346 ms |

`vanilla:physics` still derives what each state does to who moves through it, which costs as much as before.

The block states of features (`StateRegistry`: properties, flags, class chains and new block entities) are in the file too ([issue 2981](https://github.com/orewyn/orewyn/issues/2981)). Release builds of b60269f without and with it, one persistent world, no plugin directory, on another 4-core x86-64 cloud machine, both with the earlier tables in the file. A second start opens none of the four reports for them.

| | From the JSON files | From `prepared.bin` |
|---|---|---|
| Instructions of the block states (`StateRegistry`) | 750 M | 56 M |
| Instructions up to the start of the plugin host | 2.46 G | 1.76 G |
| Time until the instance listens (median of 15 starts, three sittings) | 390 to 405 ms | 315 to 318 ms |

The registries, tags and recipes are in the file too ([issue 2983](https://github.com/orewyn/orewyn/issues/2983)): `network.json`, `reports/registries.json` and the files under `tags/` and `recipe/`, the latter as compact JSON text. Release builds of 184b8cf without and with it, one persistent world, no plugin directory, on another 4-core x86-64 cloud machine, both with the earlier tables in the file. A second start opens none of these files (913 tag and 2,107 recipe files before). The instructions are those up to the end of `running::load::load`, which is before the plugin host, so they do not compare with the rows above.

| | From the JSON files | From `prepared.bin` |
|---|---|---|
| Instructions of the tags and recipes (`Content::load_with`, and reading its section) | 183 M | 154 M |
| Instructions of the registry report (parsing it, or reading its section each time) | 122 M | 75 M |
| Instructions up to the end of `running::load::load` | 2.21 G | 2.10 G |
| Time until the instance listens (median of 15 starts, three sittings) | 282 to 288 ms | 248 to 256 ms |

What the loot tables are made from is in the file too ([issue 2986](https://github.com/orewyn/orewyn/issues/2986)): the item reports, and the files of loot tables, predicates, enchantments and number providers as compact JSON text. Tags and data packs are applied when the tables are built, as before. Release builds of ac6c032 without and with it, one void world, no plugin directory, on another 4-core x86-64 cloud machine, both with the earlier tables in the file and with `MALLOC_ARENA_MAX=2`, which keeps the binary from starting itself again under valgrind. For the instructions, both builds read the loot tables before the plugin host instead of inside it. For the loot tables, a second start opens no item report and no file under `loot_table/`, `predicate/` or `enchantment/`; the combat values of the kernel still read the enchantment files.

| | From the JSON files | From `prepared.bin` |
|---|---|---|
| Instructions of the loot tables (`Book::load`) | 358 M | 199 M |
| Of that, reading the files, or their section | 192 M | 59 M |
| Instructions up to the start of the plugin host | 1.47 G | 1.31 G |
| Time until the instance listens (median of 15 starts, three sittings, twice) | 171 to 182 ms | 144 to 148 ms |

The spawn cycle, the biomes and the path report are in the file too ([issue 2987](https://github.com/orewyn/orewyn/issues/2987)): `reports/spawn.json`, `reports/path.json`, and what the spawn cycle and the block rules read of the biome, mob variant, dimension type, timeline and structure files. Parsing was the smaller cost. The height predicates of features and the spawn facts of block states looked up a tag for each state or block; both depend on tags, so they are still built at each start, and now look each tag up once. Release builds of 8b9dc6e without and with the change, one world with `vanilla:physics`, no plugin directory, on a 4-core x86-64 cloud machine, both with the earlier tables in the file. For the instructions, both builds ran with the pooling allocator of Wasmtime switched off, which valgrind cannot map, so the count goes past the start of the plugin host. The path report is read only when a plugin asks for paths, so this start does not read it.

| | Before | After |
|---|---|---|
| Instructions of the spawn cycle (`spawning::read`) | 133 M | 11 M |
| Of that, the facts of block states (`states::tagged`) | 102 M | 4 M |
| Instructions of the height predicates (`HeightPredicates::new`) | 214 M | 5 M |
| Instructions of the block data (`blocks::Data::from_tables`) | 81 M | 53 M |
| Instructions of the load (`running::load::load`) | 1.66 G | 1.31 G |
| Time until the instance listens (median of 15 starts, three sittings) | 165 to 167 ms | 126 to 128 ms |

Each table used to read the whole file of 4.4 MB for its one section, about 20 times in a start, and the start looked at every vanilla loot and advancement file for those that the filter of a data pack hides. Now a read takes the header and its section, and the folders are walked only when a pack has a filter ([issue 2782](https://github.com/orewyn/orewyn/issues/2782)). Release builds of 5ef2a4f without and with the change, one persistent world, no plugin directory, on a 4-core x86-64 cloud machine at 2.3 GHz. So a start without plugins listens within 100 ms.

| | Before | After | Budget |
|---|---|---|---|
| Time until the instance listens (median of 15 starts, three sittings) | 105 to 107 ms | 89 to 93 ms | 100 ms, by hand |
| Bytes that a start allocates | 164.7 MB | 80.2 MB | 90 MB |
| Allocations of a start | 837,789 | 828,301 | 850,000 |

The time depends on the machine, so no test holds it ([ADR-0208](../adr/ADR-0208-performance-does-not-block-merges.md)). `crates/orewyn/tests/memory_cost.rs` holds what a start allocates, which grows when a start parses a vanilla file again or reads more of the prepared file than it needs.

What a format can save, on the same files (median of seven, one thread; "tree" is a generic tree of values, so a typed table is cheaper):

| Files | Open and read | JSON to a tree | MessagePack to a tree | `postcard` to a tree | `postcard`, JSON kept as text |
|---|---|---|---|---|---|
| Items, 1,686 files | 3.0 ms | 4.1 ms | 3.8 ms | 1.7 ms | 0.2 ms |
| Advancements, 1,919 files | 4.2 ms | 4.4 ms | 3.8 ms | 2.3 ms | 0.2 ms |
| Recipes, 2,107 files | 3.5 ms | 2.1 ms | 2.1 ms | 1.2 ms | 0.2 ms |
| Loot tables and predicates, 1,476 files | 2.1 ms | 3.0 ms | 2.7 ms | 1.7 ms | 0.1 ms |
| Tags, 913 files | 1.9 ms | 0.9 ms | 0.8 ms | 0.7 ms | 0.1 ms |
| `blocks.json` | 0.7 ms | 33.1 ms | 28.1 ms | 14.6 ms | 0.4 ms |
| Other reports, `network.json` and biomes, 77 files | 0.7 ms | 43.7 ms | 42.1 ms | 20.1 ms | 0.5 ms |

All of it is 16 ms of reading and 91 ms of parsing when each file is parsed once. The rest of the start is parsing a file again and building the tables. The start is to listen within 100 ms, with the tables in a prepared file ([ADR-2971](../adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).

### The reports that the start reads

`blocks.json` (7.8 MB) and `reports/behaviour.json` (1.9 MB) were each parsed into a tree of the whole file, the second one twice. They are now read into typed values as they go, one block or one state at a time, and the keys that no reader needs are skipped ([ADR-0186](../adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).

One void world, no plugin, release build of 30b6cfc without link-time optimisation, 4-core x86-64 Linux, `MALLOC_ARENA_MAX=2`. The heap is the peak of the bytes asked of the allocator, from one `heaptrack` run. Resident memory is from `/proc/<pid>/status` 8 s after the start, the median of five starts.

| What | Before | After |
|---|---|---|
| Heap, peak | 86 MB | 63 MB |
| Resident | 141 MB | 122 MB |
| Resident, anonymous (`RssAnon`) | 95 MB | 76 MB |

### Memory

What [ADR-0186](../adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md) changed. Release build, system allocator, 4 cores, the default vanilla world with seed 1, view distance 8. "Resident" is the peak resident size of the process; "in use" is what the allocator has handed out (`malloc_stats`).

| Load | Before | After |
|---|---|---|
| Start on a new world (with the spawn search), time to `listening` | 757 ms | 195 ms |
| Start on a saved world | 193 ms | 85 ms |
| No players, new world, resident | 112 MB | 29 MB |
| No players, saved world, resident | 112 MB | 22 MB |
| Players at spawn, 361 chunks loaded, resident | 250 MB | 92 MB |
| The same, in use | 163 MB | 31 MB |
| The same with `MALLOC_ARENA_MAX=2 MALLOC_TRIM_THRESHOLD_=131072`, resident | | 45 MB (peak 65 MB) |
| 300 players in a void world, resident for each player | 40 KB | 40 KB |

`memory_cost` holds what stays allocated (`cargo test --release -p orewyn --test memory_cost -- --nocapture`, after `cargo xtask extract-data`). These bytes are the same on every machine.

| What | Before | Now | Budget |
|---|---|---|---|
| Block registry and light table | 12.4 MB, and the instance held the registry three times | 2.5 MB, once | 2.7 MB |
| A lit overworld chunk with ground in eight sections | 25 KB | 24 KB | 26 KB |
| The block states of features, which block behaviour and the facts of `host:registry` read too, once for the instance ([ADR-2688](../adr/ADR-2688-one-block-state-table-for-a-data-directory.md)) | 3.3 MB for each copy, two copies | 3.3 MB, once | 3.35 MB |
| Vanilla's recipe files, kept for the recipe edits of plugins ([ADR-2690](../adr/ADR-2690-recipe-files-are-kept-as-text.md)) | 4.5 MB, as trees of JSON values | 0.86 MB, the files as text | 1 MB |
| The tags of the vanilla data and of the packs, with what their readers keep of them ([ADR-2689](../adr/ADR-2689-readers-share-the-resolved-tags.md)) | 8.1 MB: 1.3 MB of tags and a copy for each reader, measured with `heaptrack` at 6c01f32 | 0.6 MB, once | 0.7 MB |
| Plugin packages after the start, for each byte of them | 1 byte | 0 bytes: a reload reads them again | 0.05 bytes |

The instance holds each manifest once for the plugin, its copies, its jobs and the reload watcher. Before, each of them had a manifest of its own. A start with `test:status` (233 KB of package, three small manifests) kept 3.93 MB, and keeps 3.67 MB.

The world generators left the core ([ADR-0564](../adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)), so no test here holds what they keep. Before they left, the first generator of a seed kept 10.1 MB, each further worker 1.6 MB, a full biome grid cache 0.8 MB for each worker, and a generated chunk 30 KB.

What the measurements say:

- Before, the chunks were 18 MB of 127 MB of heap. Fixed tables and what each worker copied were the rest, so memory grew with the core count and not with the world.
- Of the 24 KB of the lit chunk, block states are 17.7 KB (eight chunk sections of a dozen states, 2 KiB each at vanilla's 4 bits, with their palettes), light 3 KB, the six heightmaps 1.8 KB and the fixed part of 24 chunk sections 1.2 KB. A section of one biome or one state holds nothing more than the fixed part. A heightmap keeps 9 bits a column in 288 bytes, and 16 bits only where a value is 512 or more, as in a tall dimension of a data pack.
- A player costs about 40 KB of resident memory, almost none of it heap that stays: it is what the join allocates (4.8 MB in 543 allocations) and the allocator keeps.
- When these figures were taken, the terrain step ran in the core and glibc kept what it freed for each thread. It is a plugin now (below).
- Not measured: the memory of the vanilla server under the same load after these changes, and the heap of a world with entities, which do not exist yet.

Since [ADR-0551](../adr/ADR-0551-entities-indexed-by-role.md) the steps of the tick for living mobs, loose items, projectiles, despawning, wounds, effects, ageing, anger, mob pickup and riders visit only the entities with that role. The effect on the tick time of a survival world is not measured yet.

Each player who can pick something up asks the entity index for the loose entities in reach, and an orb finds the players near it the same way, so the step `drops` costs what lies near players and not items times players. `cargo bench -p orewyn --features metrics --bench pickup` holds 1,000 items that no player reaches. Release builds on a 4-core x86-64 cloud machine, one run each:

| Step `drops` | 1 player | 50 players | 50 against 1 |
|---|---|---|---|
| A search of all players for each item | 586 µs | 1,920 µs | 3.28 |
| A search of the index for each player | 654 µs | 683 µs | 1.04 |

### What generator copies keep

Each spare copy of a plugin generator holds its linear memory, about 22 MB resident for `fallow:world-gen`. Release builds of 5ef2a4f without and with [ADR-3895](../adr/ADR-3895-idle-spare-copies-are-dropped.md), `fallow:world-gen` of the same SDK, seed 1, view distance 8, one player at spawn, 289 chunks received, 4-core x86-64 Linux, one run each. "Made" is resident when the chunks have arrived, "rested" is resident 75 s later. Heap in use (`malloc_stats`) is 79 MB in every run.

| `tick.workers` | Made, before | 20 s later, before | Made, after | Rested, after |
|---|---|---|---|---|
| 2 | 182 MB | 182 MB | 183 MB | 159 MB |
| 4 | 233 MB | 233 MB | 228 MB | 160 MB |
| 8 | 331 MB | 331 MB | 329 MB | 164 MB |

Of the rested size, about 44 MB are pages of the binary. `MALLOC_ARENA_MAX=2 MALLOC_TRIM_THRESHOLD_=131072` takes 3 % off the size before the change.

### Allocator arenas

How many glibc arenas the binary allows ([ADR-4017](../adr/ADR-4017-one-arena-for-each-core-and-one-more.md), [issue 3859](https://github.com/orewyn/orewyn/issues/3859)). Measured on 2027-01-02 on one 4-core x86-64 cloud machine, release builds of `efceffe` with the [Fallow](https://github.com/orewyn/fallow) world generator (`769f46b`). "Lower trim" is `MALLOC_TRIM_THRESHOLD_=131072`. The cap before was 2 arenas. The rows for 5 and 8 arenas under "Pregeneration" are from a second sitting.

Pregeneration of 64 by 64 chunks, median of five seeds, and 12 players of the `explore` scenario of [gauge](https://github.com/orewyn/gauge) who fly into new land (60 s of warm-up, 90 s measured, players on the same machine), median of three runs. The tick is the 99th percentile of the tick duration, which gauge reads from histogram buckets. Memory is the peak resident size.

| Allocator | Pregeneration, chunks/s | Peak | Flying, 99th percentile tick | Chunks/s | Peak |
|---|---|---|---|---|---|
| glibc, 2 arenas | 207 | 388 MB | 30 ms | 216 | 992 MB |
| glibc, 4 arenas (one for each core) | 213 | 405 MB | 30 ms | 222 | 1,020 MB |
| **glibc, 5 arenas** | 213 | 414 MB | 30 ms | 223 | 1,035 MB |
| glibc, 8 arenas | 218 | 465 MB | | | |
| glibc, 32 arenas (its own default) | 225 | 502 MB | 30 ms | 219 | 1,102 MB |
| glibc, 2 arenas, lower trim | 198 | 359 MB | 40 ms | 209 | 955 MB |
| glibc, 4 arenas, lower trim | 205 | 369 MB | 30 ms | 214 | 982 MB |
| mimalloc | 230 | 528 MB | 30 ms | 215 | 1,228 MB |

The differences in chunks a second are close to the spread between runs. A stand-alone program that only allocates shows what they hide: each thread keeps 256 live blocks and replaces one at a time. Nanoseconds for one allocation and one free:

| Arenas | 16 to 916 bytes, 1 thread | 4 threads | 2 to 8 KB, 1 thread | 4 threads |
|---|---|---|---|---|
| 2 | 34 | 116 | 122 | 1,546 |
| 4 | 21 | 30 | 122 | 587 |
| **5** | 21 | 26 | 122 | 140 |
| 8 | 25 | 21 | 124 | 163 |
| 4, lower trim | 22 | 27 | 146 | 560 |

Not measured: 16 cores or more, where the cap is 17 or more and the memory it costs is unknown.

### The items of loot

`loot::Items` keeps each default component of the items once, as JSON text, and not as a tree of JSON values for each item ([ADR-2687](../adr/ADR-2687-loot-keeps-item-defaults-as-text.md)). `crates/orewyn-behaviour/tests/item_defaults_alloc.rs` holds what it keeps to 1 MB. The server figures are from the start measured above, at 7b53319.

| What | Before | After | Budget |
|---|---|---|---|
| The items of loot, bytes that stay allocated | 6.6 MB | 0.65 MB | 1 MB |
| Heap of a void world at its peak | 63.2 MB | 57.1 MB | |

### The tick under load

`cargo bench -p orewyn --features metrics --bench load` (after `cargo xtask plugins`) runs the kernel and the plugin host with no network and no recording. It prints the [time of each step](../guides/benchmarks.md#the-steps-of-a-tick) and the median tick, and the mean time that a tick spends in the plugin: packing its input, the call, and reading its output. Players stand 1,024 blocks apart. Measured on 4 shared cores, the median and the range of three runs, release build without link-time optimisation. "Before" is `b51fd49`; "after" has the changes of issues [338](https://github.com/orewyn/orewyn/issues/338), [339](https://github.com/orewyn/orewyn/issues/339) and [343](https://github.com/orewyn/orewyn/issues/343).

| Load | Players | In the plugin, before | In the plugin, after |
|---|---|---|---|
| A query plugin, called after a pause of 5 ms | 1, who stands still | 62 µs (58 to 63) | 41 µs (40 to 47) |
| A query plugin, called each tick | 10 | 11 µs (9 to 14) | 5.5 µs (5.3 to 5.7) |
| A query plugin, called each tick | 100 | 57 µs (55 to 66) | 36 µs (35 to 39) |
| A WebAssembly plugin reacts to each move | 10 | 38 µs (22 to 44) | 12 µs (11 to 14) |
| A WebAssembly plugin reacts to each move | 100 | 136 µs (130 to 139) | 103 µs (102 to 113) |
| A WebAssembly plugin decides each move and answers it with a message | 10 | 78 µs (55 to 82) | 34 µs (32 to 81) |
| A WebAssembly plugin decides each move and answers it with a message | 100 | 366 µs (347 to 379) | 402 µs (337 to 489), no gain that shows above the noise |

- The first call after a pause no longer wakes the epoch clock, which took 17 to 25 µs of the caller's time ([ADR-0314](../adr/ADR-0314-the-epoch-clock-dozes-between-calls.md)). With 100 players a tick of this benchmark takes about 4 ms, so there too the clock slept before each call.
- A move that no plugin watches is not an event.
- The rest of the tick is not the plugins. Without a plugin, 100 players who stand 1,024 blocks apart and move took 1.5 ms a tick at `a1cd6ab`, of which 0.42 ms is the tracking of players (the step `player_tracking`).
- Tracking looks at every pair in view ([ADR-3661](../adr/ADR-3661-tracking-has-no-time-target-of-its-own.md)), so a crowd in one place costs more than its share. The same benchmark with temporary cases that are not committed, players two blocks apart, one run each on 4 shared cores, medians:

  | Players together | Tracking | Whole tick |
  |---|---|---|
  | 100, who stand still | 0.29 ms | 1.1 ms |
  | 64, who walk | 0.33 ms | 1.0 ms |
  | 128, who walk | 1.0 ms | 2.4 ms |
  | 256, who walk | 3.8 ms | 6.6 ms |
- `cargo bench -p orewyn --bench bystanders`: one player moves, one native plugin decides and reacts, and other plugins do not listen. A tick with 1, 64 and 1,024 such plugins took 30, 48 and 473 µs before the kernel had a table of who hears what, and 35, 35 and 36 µs with it ([ADR-0573](../adr/ADR-0573-one-table-says-which-plugin-hears-an-event.md); 4 shared cores, one run each).
- A tick still copied the list of running plugins, which `host:instance` reads, and asked every plugin whether its pause had ended. The list is now shared, and a tick without a paused plugin asks none ([issue 339](https://github.com/orewyn/orewyn/issues/339)). In `--bench bystanders`, each tick has about 100 instructions less for each plugin that does not listen (callgrind; what is left is the save every `save-interval-ticks`). The median tick with 1,024 such plugins went from 248 to 339 µs to 237 to 264 µs, with 233 to 255 µs for one (three runs of each build in turn, 4 shared cores).
- Float maths in a plugin costs no check for NaN values any more ([ADR-0570](../adr/ADR-0570-nan-bits-are-the-processors.md)). The terrain step of world generation as WebAssembly went from 13.7 to 9.3 ms a chunk (median of 18 rounds each).
- Building a plugin for speed pays for heavy maths only: with `opt-level = 3` in place of `"s"` the terrain step went from 12.3 to 9.6 ms a chunk (median of 12 rounds each), and the two plugins of the table above that handle moves showed no clear difference (two runs each). The [generator guide](../guides/sdk/generators.md#build-and-test) says so.
- The SDK gives a plugin a `memcmp` that compares eight bytes at a time ([issue 1571](https://github.com/orewyn/orewyn/issues/1571)). In a small WebAssembly module built as a plugin is (`opt-level = "s"`), 1,000 lookups in an ordered map with 1,000 block-like names went from 0.71 to 0.22 ms, and comparing equal ranges of 1 KiB from 1.25 to 0.18 µs each. Two ranges of four bytes that differ in the last one take about a seventh longer (6.6 to 7.5 ns).
- The whole instance with walking players (`orewyn-bench`, the `walker` behaviour, 100 to 400 players, no plugin) uses 8.4 µs of CPU for each player and tick. The tick loop is 1.2 µs of that. The rest is the network side, which wakes once for each packet.

### Block writes

`cargo bench -p orewyn --bench block_edit` (after `cargo xtask extract-data`): a native plugin places or removes 1,024 glowstone blocks on flat stone in every tick, 16 in each of 64 chunks, with neighbour updates, while one player watches. The numbers are what a changed block costs above an idle tick. Measured on 4 shared cores, one run each. "Before" is the chunk sharing of [ADR-3243](../adr/ADR-3243-a-chunk-clone-shares-its-parts.md) alone:

| For each changed block | Before | After |
|---|---|---|
| Time | 3.9 µs | 2.0 µs |
| Allocations | 6.5 | 1.2 |
| Bytes | 2,536 | 524 |

Later, with air passed over ([issue 382](https://github.com/orewyn/orewyn/issues/382)). Median of five runs of each build, the two taking turns, on 4 shared cores of another machine, so compare the columns and not the two tables:

| For each changed block | Before | After |
|---|---|---|
| Time | 2.55 µs | 1.64 µs |
| Allocations and bytes | 1.24, 471 | 1.24, 471 |

- A neighbour or shape update of air does nothing. A provider says which states are inert (`BlockBehaviour::is_inert`), and the kernel passes a run of their updates over with one search of the chunk map.
- A heightmap changes in place, and a column is scanned only when the changed block was its top for that map.
- The vanilla provider finds the growth rules of a block once, when it reads its data, and not by class name on every update.
- The hooks around a change read its neighbours [without a search for each read](#block-reads). Their provider is [found by the state number](#finding-who-answers-for-a-block).

### Block reads

A block hook reads through a view that keeps the chunk and the chunk section of its last read (`WorldChunks::near`). The place of a value in a packed section is a multiplication and no division. `cargo bench -p orewyn-kernel --bench reads` reads the 3 x 3 x 3 blocks around a position in a loaded world, from the world and through that view. Measured on 4 cores of a 2.1 GHz Xeon; "before" is the world at `8ca0407`.

| For each read | Before | From the world | Through the view of a hook |
|---|---|---|---|
| Block state | 18 ns | 14 to 16 ns | 7.5 ns |
| Light | 22 ns | 17 to 19 ns | 9 to 14 ns |
| Biome | 20 ns | 18 ns | 7 to 9 ns |

About 1.5 ns of each figure is the loop of the benchmark. The view has not reached 5 ns for each read: what is left is the virtual call, the check of the section and the look through its palette.

`cargo bench -p orewyn --bench block_edit` also places 16 water sources, lets them flow for 60 ticks, takes them away for 60 ticks, and prints the mean tick. Median of five runs of each build, the two taking turns: 1.01 ms before and 0.81 ms after, of which an idle tick is about 0.14 ms. The time of a changed block did not change beyond the noise.

The hooks of live blocks, such as redstone, write while they read, so they still search the chunk map for each read.

### Entities that plugins read

After each tick the kernel publishes what plugins read in the next: their own entities, the values of every entity and the boxes that rays hit. Each is a map that stays, and a tick writes only what changed ([ADR-0576](../adr/ADR-0576-publish-what-changed.md)). `cargo bench -p orewyn --features metrics --bench load` owns armour stands with `test:horde`, which also traces a ray and reads an entity by UUID, so all three maps are published. Measured on 4 shared cores, one run, release build without link-time optimisation; "before" is `f73291d`:

| Entities | That move each tick | Publishing before | Publishing after | Tick before | Tick after |
|---|---|---|---|---|---|
| 100 | 0 | 88 µs | 0.3 µs | 0.23 ms | 0.08 ms |
| 10,000 | 0 | 9.7 ms | 1.7 µs | 20.0 ms | 9.2 ms |
| 10,000 | 100 | 10.5 ms | 0.25 ms | 20.6 ms | 9.7 ms |

A tick then reads only the entities that a step has work for: tracking takes those in the columns that a watcher may see, the blocks that entities touch and the hunt for prey take those in the footprints, and the gauge of mobs is a count that the index keeps ([ADR-1714](../adr/ADR-1714-a-tick-reads-only-the-entities-near-someone.md)). The same benchmark with no player in the world, on 4 shared cores, one run each; "before" is `7b53319`:

| Entities | That move each tick | Tick before | Tick after |
|---|---|---|---|
| 100 | 0 | 0.16 ms | 0.11 ms |
| 10,000 | 0 | 10.2 ms | 0.11 ms |
| 10,000 | 100 | 11.4 ms | 0.73 ms |

A living mob that no player keeps active, or one with `NoAI` that stands still, is not marked as changed, so the tick does not index or publish it again ([issue 3820](https://github.com/orewyn/orewyn/issues/3820)). 10,000 living mobs with no player, in a kernel with no plugin, median of 400 ticks, three runs, release build, 4 shared cores, with a temporary timing case that is not committed:

| Each tick | Before | After |
|---|---|---|
| `living` step | 2.2 to 2.3 ms | 1.5 to 1.7 ms |
| Publishing | 5.1 to 5.6 ms | 1 µs |

### A plugin that follows blocks

`cargo bench -p orewyn --bench calls` (after `cargo xtask plugins`) also reads 4,096 blocks of one section in one call of `test:sections`, a plugin on the SDK: with `ctx.block`, which copies the section once through `host:blocks/read.section` and keeps it until the call ends ([ADR-0575](../adr/ADR-0575-a-plugin-reads-a-section-in-one-call.md)), and with `ctx.blocks` of one position for each block, which is what `ctx.block` did before. Measured on 4 shared cores under a load of 9 to 12, five runs, median and range:

| Way | 4,096 reads | 1 read |
|---|---|---|
| `ctx.block` | 76 µs (66 to 113) | 5.5 µs (4.9 to 7.7) |
| A host call for each block | 2,200 µs (1,871 to 3,246) | 0.5 µs (0.4 to 1.0) |

The copy of the section is 19 to 33 times faster for reads that stay in one section, 29 times at the medians. A lone read costs about ten times what it did, as it copies 16 KiB: `ctx.blocks` is the call for positions that lie far apart. The load raised all times; the issue measured 0.4 ms for the old way on an idle machine.

#### Allocations of a watched event

An event carries its type and its world as shared names ([issue 340](https://github.com/orewyn/orewyn/issues/340)): a host event's type is a static string, a world's name is one shared copy, and the definition of the event is shared with the catalog. An event that no plugin decides about is not merged. `crates/orewyn-kernel/tests/events_alloc.rs` holds such an event to the box of its parts.

`--bench load` and `cargo bench -p orewyn --features metrics --bench kernel_events` count allocations. A watched move is the allocations of a tick with the plugin less those of a tick with no plugin, for each of 100 players. A status ping is one of 2,000 in bursts of 50 with one native handler, with what the caller allocates. Release build without link-time optimisation, 4 shared cores, two runs that agree; "before" is `8b9dc6e`.

| Allocations | Before | After |
|---|---|---|
| A move that a WebAssembly plugin reacts to | 6.7 | 3.6 |
| A move that a WebAssembly plugin decides and answers with a message | 13.2 | 10.0 |
| A status ping with 1 handler | 52 | 40 |
| Each further handler of a status ping | 16.5 | 13.4 |

The tick time of these rows did not change beyond the noise. What is left for a watched move is the box of the event and the two names that each plugin copy gets as owned strings, because the WIT records hold strings.

The first targets of the issue, half the allocations and a quarter less tick time, were dropped ([issue 3706](https://github.com/orewyn/orewyn/issues/3706)). The allocations over target are a few microseconds of a 50 ms tick, so reaching them would not show in the tick time, and most of what is left of a move is the plugin contract.

### A walking player with vanilla physics

`world:player-walk`: players who walk in a flat world (`test:flat`), with and without the `physics` line, which turns the movement check of [ADR-0214](../adr/ADR-0214-player-movement-in-vanilla-physics.md) on. Release build, 4 shared cores, clients on the same machine, both runs on the same schedules.

CPU for each tick, whole instance:

| Players | With physics | Without |
|---|---|---|
| 8 | 1.2 ms | 1.2 ms |
| 64 | 18.2 ms | 24.5 ms |
| 256 | 136.7 ms | 138.8 ms |
| 512 | 141.0 ms | 139.2 ms |

- The fitted cost is 0.33 ms of CPU for each player and tick in both runs, so what the check costs is within the noise of this machine. The fitted tick median differs by 13 µs for each player (186 µs against 173 µs), which is no more reliable.
- Allocations rise from about 7,560 to 9,090 for each player and tick with physics.
- From 256 players the machine is saturated: the CPU time stops growing and the tick takes longer than 50 ms at 512, mostly in making and sending chunk packets.
- ponytail: one move alone is not measured; a `criterion` benchmark of one physics tick would give its cost without the network noise.

### A survival world with mobs

`world:survival` gives each player an area of its own of `vanilla:overworld` in survival on hard (view distance 8), where the spawn cycle, mob AI, mob physics, entity tracking and block ticks run. `world:pen` summons a fixed herd of cows into a fenced pen on the flat world with the spawn cycle off, so it gives the cost of one mob. Release build, 4 cores of a 2.3 GHz Xeon, clients on the same machine, one run for each size.

| `world:survival`, players | Mobs alive | Median tick | 99th percentile | Peak memory |
|---|---|---|---|---|
| 1 | 130 | 2.7 ms | 3.9 ms | 565 MiB |
| 2 | 253 | 5.7 ms | 8.9 ms | 663 MiB |
| 4 | 583 | 12.3 ms | 16.0 ms | 903 MiB |

| `world:pen`, cows | Median tick | 99th percentile |
|---|---|---|
| 0 | 0.31 ms | 0.41 ms |
| 50 | 0.78 ms | 1.16 ms |
| 200 | 1.79 ms | 2.20 ms |
| 800 | 5.91 ms | 6.79 ms |

- A player's simulated area costs about 3 ms a tick, so one core holds about 16 areas in a 50 ms tick if nothing else runs.
- A cow costs about 7 µs a tick.
- A cow whose mind is in a plugin, through `orewyn:mobs/api`, costs about 14 µs a tick at 800 cows, against 10 µs built in, in a later run of both on the same kind of machine ([ADR-1771](../adr/ADR-1771-the-built-in-mobs-do-not-cross-the-contract.md)).
- A cow whose mind is in a plugin allocates 11.6 times a tick, against 10.9 built in, at 800 cows with no client that sees them ([ADR-3181](../adr/ADR-3181-a-mob-s-block-question-allocates-nothing.md)). The step `native_mobs` takes 7.1 ms against 2.5 ms, on 4 cores, one run: `cargo bench -p orewyn --features metrics,testclient --bench mobs`.
- Eight areas are not measured: the workers were still making terrain after four minutes, and meanwhile the median tick was 0.75 to 1.3 seconds. The measurement stops at 4 players.
- Vanilla is not measured under this load.

### Steps that call a plugin for its blocks

Measured for issue [3991](https://github.com/orewyn/orewyn/issues/3991) on 2027-01-02: all of Fallow 0.1.1 on Orewyn `f3b664fb5`, an overworld, a Nether and an End that it generates, with two survival players who stand still in each. In the overworld, 8 smelting furnaces with 16 hoppers, a pair of observers that face each other and 24 mobs stand near a player. One run of 400 ticks, 4 shared cores, release build without link-time optimisation, with counters that are not committed.

| Step | Time for each tick, all worlds | Of it, calls for claimed blocks | Calls for each tick |
|---|---|---|---|
| `blocks` | 16.2 ms | 10.3 ms | 7.7 |
| `claimed_entities` | 1.4 ms | 1.0 ms | 2.0 |
| The other steps from `push_carts` to `flight` | 1.0 ms | none | none |

- The overworld and the Nether called a plugin in these two steps in every tick, and in no other step. The End called none.
- Random ticks of lava in the Nether (`fallow:fire`) were 7.3 ms of the calls.
- So worlds on the workers call their plugins from there, in turn ([ADR-3991](../adr/ADR-3991-worlds-call-their-plugins-in-turn.md)): left to the tick thread, the two steps would leave 5 % of the time to share. All of these calls are hooks that [ADR-0651](../adr/ADR-0651-block-hooks-post-their-changes-at-the-end.md) takes out of the tick.

### The spawn cycle

The spawn step keeps what it can from one tick to the next ([ADR-1519](../adr/ADR-1519-the-spawn-cycle-keeps-its-lists.md)). Measured with 8 players who stand at the spawn of a flat survival world on hard with `vanilla:physics` and view distance 8, release build with `metrics`, 4 cores, clients on the same machine, three runs of 400 ticks. The mobs of no plugin spawn there, so the figures are the step without new mobs.

| µs a tick | Before | After |
|---|---|---|
| Step `spawning` | 566 to 584 | 238 to 263 |
| Whole tick | 1,130 to 1,141 | 798 to 811 |

A sample of the allocations in the step found none; the whole tick went from 456 to 288.

### Speedup per core

`core:cores` runs eight flat survival worlds with two players and 100 cows each, and ten plugins of which two are heavy, on 1, 2 and 4 workers ([ADR-0579](../adr/ADR-0579-speedup-per-core-is-measured-per-step.md)). The targets for 4 cores are:

| Work | Target on 4 cores |
|---|---|
| Plugins | at least 3 times as fast as on 1 |
| The simulation of several worlds | at least 2.5 times as fast as on 1 |

Neither is met yet. Measured on 4 cores of a 2.1 GHz x86-64 machine, the clients on the same machine, bench profile without the counting allocator, median of 3 runs, with the mobs on the workers ([ADR-0552](../adr/ADR-0552-mobs-compute-on-the-workers.md)):

| Step | ms a tick on 1 worker | Speedup on 2 | Speedup on 4 |
|---|---|---|---|
| whole tick | 12.38 | 1.05 | 1.14 |
| `living` (mob physics) | 2.38 | 1.25 | 1.74 |
| `native_mobs` (goals and paths) | 2.33 | 1.09 | 1.30 |
| `systems` (plugin ticks) | 1.66 | 1.32 | 1.35 |
| `blocks` | 1.35 | 0.98 | 0.96 |
| `send` | 1.21 | 0.86 | 0.85 |
| `environment` | 1.04 | 0.95 | 0.95 |
| `find_touching` | 0.79 | 0.96 | 0.94 |

The other steps run on one thread. In `living` and `native_mobs`, what each mob needs was still gathered and applied on the tick thread (the senses of mobs are made on the workers since [ADR-1655](../adr/ADR-1655-mobs-sense-on-the-workers.md)). Numbers from before 2026-12-26 put all players and mobs in one world: the plugin that spreads them did not start.

### Block reads of entity physics

Mobs, projectiles, carts, boats, falling blocks and explosion rays read blocks through a view that keeps the last chunk section (`Near`). This did not make `living` measurably faster. Measured with `cargo bench -p orewyn --features metrics,testclient --bench mobs` (800 cows) with `tick.workers = 1`, 4 cores, three runs each way, milliseconds a tick:

| World | `living` before | `living` after |
|---|---|---|
| View distance 2 | 2.39 to 2.55 | 2.40 to 2.56 |
| View distance 16 | 2.43 to 3.17 | 2.47 to 2.81 |

A `perf` profile of the run at view distance 16 shows that the search of the chunk map is a small part of the samples: about 0.5 % of the process is in the chunk map and about 5 % in all block reads. The largest symbols are `memcmp` (9 %), `memmove` (6 %), the entity table lookup (5 %) and the tag lookup (4 %).

### What mobs sense

800 animals in a pen with `test:herd` on 1 and 4 workers, milliseconds a tick, one run each on 4 cores (`mobs` benchmark changed to set `tick.workers`), before and after [ADR-1655](../adr/ADR-1655-mobs-sense-on-the-workers.md):

| Herd | Step | Before, 1 worker | Before, 4 | After, 1 worker | After, 4 |
|---|---|---|---|---|---|
| 800 cows | `native_mobs` | 7.0 | 7.3 | 5.2 | 5.5 |
| 800 cows | `living` | 1.5 | 1.5 | 1.4 | 1.4 |
| 400 cows, 400 sheep | `native_mobs` | not measured | not measured | 11.8 | 9.9 |
| 50 cows | `native_mobs` | 0.56 | 0.53 | 0.57 | 0.56 |

The target of 4 workers at 40% of 1 is not reached. At 800 cows the rest of `native_mobs` is about 2.7 ms in the call of the plugin, which is one thread, about 1 ms that gathers what the world has in common, and the senses (about 0.5 ms), the list of mobs that act and what they do, each under 0.3 ms. `living` moves each body in about 1 µs, which the workers hardly speed up.

### Temporary worlds from templates

`world:template-copies` gives each player a copy of a flat template of 1,024 chunks (stone in one chunk section) and writes 100 blocks in it, all in one chunk. The default world is void. The runner writes the template, and the instance preloads it. Measured on a 4-core machine, sizes 1 to 256, one repeat:

| Unit cost, for each copy | Value |
|---|---|
| Memory, with its one player (`peak-rss-kib`) | about 180 KiB |
| Tick time (`tick-median-ms`) | about 0.013 ms |
| CPU for each tick (`cpu-ms-per-tick`) | about 0.06 ms |
| Bytes to the player | about 37,000 (81 chunks) |

The memory for each copy is far below the size of the template: a copy holds the chunks that it changed and a reference for each chunk in view. Tick time and CPU grow no faster than the copies (exponent 0.72 to 0.73), so creating a copy costs the same whichever number it is. Creation time has no metric of its own.

### `vanilla:overworld`

Measured on the same 4-core machine, one core unless said, release build, seed 1, with `cargo test --release -p orewyn chunk_cost -- --ignored --nocapture` and `cargo test --release -p orewyn --test it chunk_cost -- --ignored --nocapture`:

| Unit cost | Value |
|---|---|
| Terrain, surface, carvers and biomes for one chunk (one step to `carvers`), neighbouring chunks, CPU on one core | about 5 ms on a 2.1 GHz Xeon with AVX-512, `cargo test --release -p orewyn --test worldgen terrain_time -- --ignored --nocapture` |
| Memory allocated for one chunk | 2.8 MB in 1,400 calls (9.4 MB before density was kept by cell, 53 MB before the ore veins) |
| Conversion of a chunk to the chunk model and its heightmaps, part of the first row | 11 million instructions, about 1.2 ms (98 million, about 10 ms, while each block was written by itself) |
| First chunk of a worker, with its generator built | about 100 ms |
| Light for one chunk of generated terrain (3 by 3 chunks read) | 0.05 to 0.10 ms, see below |
| Spawn search (climate search, then the walk over generated chunks) | a few chunks, so about 1 s |

**Against vanilla.** A Java program ran vanilla 26.4.1 over the same work (noise biomes, block biomes, carvers, density, aquifer, ore veins, surface rules, heightmaps; no features, light or scheduling), JIT warm, and the `terrain_time` test fills the same chunks (seed 1, areas of 8 by 8). Back to back on one core of the same machine: vanilla about 11 ms and 1.3 MB allocated for a chunk, Orewyn about 5 ms and 2.8 MB. **`vanilla:overworld` terrain is a little over 2 times as fast as vanilla, and allocates a little over 2 times as much.** The ratio depends on the host: on a 2.3 GHz machine vanilla took about 10 ms. The [target of the overworld milestone](../milestones/overworld.md) is at least 2 times less than vanilla in both, so time meets it on this host and allocation does not. The program is not in the repository.

Not measured: save time for each chunk, the peak memory of either side, and features against vanilla.

**Features in the served world.** Each chunk is decorated once, in a fixed order, and what its decoration changed is kept and written into the 9 chunks around it. Measured with `cargo test --release -p orewyn features_cost -- --ignored --nocapture` on a 4-core container, 16 by 16 chunks of the forest at seed 12345, terrain and features together:

| Work | 1 worker | 4 workers |
|---|---|---|
| Wall time for each chunk of the area | 50 to 65 ms | 22 to 24 ms |
| Decorations for each chunk of the area | 1.93 (the area's edge; 1 as the area grows) | 1.93 |
| The first chunk of a world, which needs 84 decorations | 3 to 4 s | the same, unless its neighbours are asked for with it |

Before, a chunk took about 240 ms of one core, because each request decorated 9 chunks to keep one. The server keeps up to 1,024 undecorated chunks (packed by chunk section) and 2,048 decorations (62 KB on average, the largest seen 132 KB). Vanilla's features are not measured, so the ratio to vanilla is still open.

### Lighting, chunk packets and region files

Measured in December 2026 on one core of a 4-core container, on 36 chunks of seed 1 terrain with no features, release build. Java is vanilla 26.4.1 on JDK 25, JIT warm, on the same bytes.

| Work for one chunk | Orewyn | Java | Orewyn before |
|---|---|---|---|
| Initial light | 0.04 to 0.07 ms, by terrain: see the next table | 0.12 to 0.32 ms | 3.7 ms |
| Build and serialise the chunk packet (36 to 45 kB; 57 kB with the open sky) | 0.009 to 0.011 ms | not measured | 0.29 ms |
| Frame and compress it, once | 0.17 to 0.29 ms (libdeflate) | 0.39 to 0.98 ms (`Deflater`), for each player | 0.33 ms, for each player |
| Compressed bytes on the wire | 1,971 to 4,505 | 1,994 to 4,486 | 2,121 |
| The same chunk for each further player | copy and encrypt | the compression again | everything again |
| NBT bytes to tree | 0.05 ms | 0.07 ms | 0.05 ms |
| Tree to chunk model | 0.06 ms | not measured | 0.56 ms |
| Inflate from the region file | 0.05 ms | 0.10 ms | 0.04 ms |
| Chunk model to NBT bytes | 0.12 ms | 0.10 ms for the tree to bytes alone | 0.77 ms |
| Compress and write to the region file | about 0.3 ms | 0.44 ms to compress alone | 0.49 ms |

Light depends on the terrain, so it is measured on three places of seed 1 ([ADR-0182](../adr/ADR-0182-light-spreads-only-where-it-can-matter.md)): 36 chunks of each, as vanilla generates them without features. The vanilla engine is given twice: all 64 chunks lit in one run, its best case and what a busy server does, and one chunk at a time. Measured in January 2027 on one core of a 4-core 2.3 GHz Xeon, release build, vanilla 26.4.1 on JDK 25, the best of 7 runs of each side in turns. The machine's speed varied by half between runs, so only the best runs are compared.

| Light for one chunk | Orewyn | Vanilla, one run | Vanilla, one at a time | Orewyn before [issue 329](https://github.com/orewyn/orewyn/issues/329) |
|---|---|---|---|---|
| Ocean | 0.043 ms | 0.316 ms | 0.637 ms | 0.047 ms |
| Land with hills and caves | 0.061 ms | 0.122 ms | 0.153 ms | 0.080 ms |
| Coast | 0.066 ms | 0.189 ms | 0.298 ms | 0.090 ms |

**Light on land is 2.0 times faster than the vanilla engine's best case, with no margin**: ocean is 7 times and coast 2.9 times faster. Each chunk is still lit with its eight neighbours ([ADR-3695](../adr/ADR-3695-a-wave-of-chunks-is-still-lit-one-chunk-at-a-time.md)).

To measure it, record the terrain of the three places, run the test, then run vanilla on the files that the test writes. The recording replaces the terrain recording of seed 1, so record that one again afterwards.

```sh
cargo xtask reference-chunks --accept-eula --set terrain --seed 1 --places '0,0;20,20;150,-20'
cargo test --release -p orewyn --all-features --test it initial_light_cost -- --ignored --nocapture
CP="$(find .cache/libraries .cache/versions -name '*.jar' | tr '\n' ':')"
for place in ocean land coast; do
  java -cp "$CP" crates/orewyn/java/LightBench.java target/light-$place.bin 100 together
done
```

The chunk packet is measured on the same three places with `packet_cost` ([ADR-0183](../adr/ADR-0183-the-chunk-packet-leaves-out-the-open-sky.md)).

| Chunk packet | Ocean | Land | Coast |
|---|---|---|---|
| Build | 0.009 ms | 0.009 ms | 0.011 ms |
| Frame and compress, once for all players | 0.167 ms | 0.228 ms | 0.292 ms |
| Vanilla `Deflater`, for each player | 0.385 ms | 0.583 ms | 0.984 ms |

**Light on land is 1.4 times faster than the vanilla engine's best case, not 2 times.** Each chunk is lit with its eight neighbours, so each chunk section's masks are written by nine lightings and light is spread around the surface of nine chunks to keep one; the vanilla engine lights each chunk once. Open: lighting a strip of chunks in one grid (4 chunk areas for each chunk of a strip of 6, instead of 9), which needs the kernel to hand over the chunks of a tick together.

### Light after a block change

`vanilla:lighting` updates the stored light with vanilla's queues ([ADR-0215](../adr/ADR-0215-block-changes-update-light-with-queues.md)), on the tick thread. The changes below are made on the chunk of the world spawn of seed 1 terrain with its 8 neighbours. Each row is one change and the change that takes it back, so it is two updates. Release build on a 4-core 2.1 GHz Xeon, vanilla 26.4.1 on JDK 25, JIT warm, the median of 7 runs of each side in turns:

| Change and back | Orewyn | Vanilla | Orewyn before [issue 331](https://github.com/orewyn/orewyn/issues/331) |
|---|---|---|---|
| A torch placed and removed | 140 µs | 338 µs | 320 µs |
| A block placed and broken on the surface | 3.4 µs | 10.5 µs | 9.4 µs |
| A column of 32 blocks opened to the sky and shut | 8.4 µs | 24 µs | 18 µs |
| 512 blocks of one chunk emptied and put back | 285 µs | 762 µs | 952 µs |

Orewyn takes under half of vanilla's time in each row. The runs of one side differ by up to a half. The fastest torch run of vanilla that was seen, 244 µs, is 1.7 times Orewyn's median.

The time follows the light that changes. A step from a block to a neighbour is arithmetic on one number, the chunk beside a chunk is looked up once, and a light section is copied only when it is written to.

To measure it, record the terrain, run the test, then run vanilla on the file that the test writes:

```sh
cargo xtask reference-chunks --accept-eula --set terrain --seed 1 --quick
cargo test --release -p orewyn --all-features --test it light_cost -- --ignored --nocapture
CP="$(find .cache/libraries -name '*.jar' | tr '\n' ':').cache/versions/26.4.1/server-26.4.1.jar"
java -cp "$CP" crates/orewyn/java/LightCost.java target/light-cost.bin
```

### `vanilla:nether`

Measured on the same 4-core machine, release build, seed 1, with `cargo test --release -p orewyn --test it nether_cost -- --ignored --nocapture`. Another process was busy during the measurement, so read the times as upper bounds.

| Unit cost | Value |
|---|---|
| Terrain, surface, carvers and biomes for one chunk (one step to `carvers`), neighbouring chunks, one core | about 13 ms |
| First chunk of a worker, with its generator built | about 19 ms |
| Block light for one chunk of generated terrain (3 by 3 chunks read; no sky light) | about 4 ms when this was measured, before [ADR-0182](../adr/ADR-0182-light-spreads-only-where-it-can-matter.md); not measured again |

`world:explore-nether` is `world:explore` in a Nether world, with `vanilla:nether` and `vanilla:lighting`, at view distance 4 (81 chunks for each player, then 9 more for each chunk flown):

| Unit cost, 1 to 16 players, 3 repeats | Value |
|---|---|
| CPU for each player | about 9 ms for each tick of the run |
| Memory for each player | about 14 MiB, mostly chunks |
| Bytes to the client for each player | about 135 KB over the run |
| Tick time, median / p99 | 0.06 / 58 ms at 1 player, 12 / 71 ms at 4, 44 / 167 ms at 16 |

The demand passes what 4 cores make between 4 and 8 players who all fly: the packet and byte counts stop growing with the players at 16, and the tick is over its 50 ms at the 99th percentile. The median tick grows faster than linearly in that range (exponent 2.7). These figures are from before [ADR-0550](../adr/ADR-0550-chunks-are-made-beside-the-ticks.md): since then no tick waits for a chunk. The scenario has not been measured again.

### The epoch clock in an instance that sleeps between ticks

Measured for issue [343](https://github.com/orewyn/orewyn/issues/343) on 2027-01-02: the `load` benchmark with a pause of 50 ms before each tick (a change that is not committed), a query plugin called each tick, the median of the mean time in the plugin of three runs, 4 shared cores, release build. "Parks at once" is the clock before [ADR-0314](../adr/ADR-0314-the-epoch-clock-dozes-between-calls.md), "dozes" is the clock of that record, and "never parks" is the same clock with no limit on its quiet looks.

| Players | Parks at once | Dozes | Never parks | Dozes, with no pause |
|---|---|---|---|---|
| 1 | 84 µs | 55 µs | 67 µs | 4.8 µs |
| 32 | 88 µs | 66 µs | 77 µs | 8.8 µs |

- The clock that dozes costs nothing that shows against one that never parks. The rest of the difference to a tick with no pause is not the clock: the benchmark does not say what it is.
- With no plugin call the thread of the clock was not woken at all. With one call each 50 ms it was woken about 480 times a second and used about 2 ms of CPU a second, against 0.3 ms for the clock that parks at once.

## Scheduled ticks

`cargo bench -p orewyn --bench ticks` (after `cargo xtask extract-data`) has two loads: 16 water sources that are poured and taken away every 80 ticks, and clocks of two observers. The numbers are allocations above an idle tick, for each source or clock and tick. Measured on 4 shared cores, release build without link-time optimisation, before and after [ADR-3388](../adr/ADR-3388-a-waiting-tick-is-a-few-numbers.md):

| Load | Before | After |
|---|---|---|
| 16 water sources | 144 allocations, 9,233 bytes | 17 allocations, 2,309 bytes |
| 256 clocks | 3.26 allocations, 303 bytes | 0.51 allocations, 152 bytes |
| 1,024 clocks | 3.17 allocations, 289 bytes | 0.43 allocations, 138 bytes |

The water flood also gained from a path search that keeps its cells as bits, not as lists.

## Crops that a plugin grows

[ADR-0561](../adr/ADR-0561-plugins-give-blocks-their-behaviour.md) gives a claimed block's random ticks to its plugin in one call for each world and tick. Measured on 2026-12-26 on the real kernel with a release build (4 cores of a 2.3 GHz Xeon, without link-time optimisation), with 9,999 wheat on farmland in the simulation distance of one player, as the median time of the whole block step of the kernel (scheduled, random and weather ticks of all chunks), with the test plugin `test:crops` claiming the wheat and, for the native figures, claiming nothing.

| `random_tick_speed` | Claimed ticks in a tick | Native block step | With the plugin | Of which the call | Blocks written, native and plugin |
|---|---|---|---|---|---|
| 3 (vanilla's) | 7 | 0.54 ms | 0.73 ms | 0.24 to 0.26 ms | 9 and 15 |
| 100 | 244 | 5.9 ms | 8.0 ms | 3.0 ms | 237 and 398 |
| 4096, first 7 ticks | about 9,900 | 165 ms | 234 ms | 87 ms | 7,600 and 12,100 |
| 4096, all ripe | about 10,000 | 74 ms | 79 ms | 0.96 ms | 76 and 0 |

The plugin of the test grows a crop on each pick, where vanilla grows it with a chance, so it writes more blocks than the native rule; most of the call is the blocks that it sets, which cost the kernel the same natively. A tick that only reads, as for ripe crops, costs about 0.1 µs for each pick. The claim holds every state of wheat, so ripe crops are still sent to the plugin, which the native rule does not tick.

## Clocks that a plugin runs

100 observer clocks, which are 200 observers, measured on 2026-12-29 on the real kernel with a release build (4 cores, without link-time optimisation), with one player, over 1,000 ticks. The test `clock_cost` in `crates/orewyn/tests/it/claimed_blocks/cut.rs` runs it: once with the core's observers and once with `test:crops` claiming them.

| Time of a whole tick | Core | Plugin |
|---|---|---|
| Mean | 1.06 ms | 1.42 ms |
| Median | 1.21 ms | 1.84 ms |

The difference is what the calls and writes of the plugin cost. It was not split further.

## Against the vanilla server

The target is to be at least 2x more efficient than the vanilla Java server, and 5x is what to strive for. Measure it with [gauge](https://github.com/orewyn/gauge), which runs Orewyn and vanilla.

### Structures (in progress)

Measured before the later terrain speed-ups, so the chunk costs here are higher than the ones above and have not been measured again. Same machine and `chunk_cost` test, 32 neighbouring chunks of seed 1, with the `structures` key on and off in one run:
Same machine, release build. Chunks: the `chunk_cost` test, 32 neighbouring chunks of seed 1 with the `structures` key on. Searches: `cargo test --release -p orewyn locate_cost -- --ignored --nocapture`, the 340 recorded `/locate` searches of seed 12345, each in a world of its own. "Before" is the first version of the structures, on the same terrain code.

In the Nether and the End, finding the starts that reach a chunk takes 0.06 to 0.2 ms, and 4 ms where a bastion is assembled (32 neighbouring chunks, seeds 1, 42 and 12345, release build).

| Unit cost | Before | Now |
|---|---|---|
| First chunk of a worker, with its generator built | 2.9 s | 0.14 s |
| One chunk, one worker | 31 ms | 33 ms |
| One chunk, wall time on 4 workers | 34 ms | 11 ms |
| The 51 searches recorded first, in all | 56.3 s | 0.29 s |
| The slowest of them (a desert village 6,600 blocks away) | 26.4 s | 0.02 s |
| All 340 searches, in all | not measured | 2.1 s |
| The slowest search | not measured | 36 ms |

The vanilla server on the same machine, timed from a command on its console to its answer, in a new world: 3.6 s for the 51 searches and 33.9 s for the 340 (10.2 s of it in the six searches that find nothing). That is 12 and 16 times Orewyn's time. It is not the same on every search: 40 of the 340 are slower in Orewyn, by 15 ms at most. Those are stronghold searches, where vanilla moved all ring positions to their biomes when the world loaded and Orewyn moves the nearest ones when asked (about 8 ms each), and searches with several terrain heights (abandoned camps, ruined portals).

Where the time went and what changed: a search built the whole start of every candidate chunk, and each terrain height (`base_column`) cost 1 ms. A search now asks only whether the wanted structure can start, and a column whose climate rules the structure's biomes out at every height costs 10 µs and no height. Ring positions are moved when asked, which is what took the first chunk of each worker 2.8 s.

Still open: a terrain height costs 0.7 ms (0.5 ms density, 0.2 ms the aquifer's surface levels), which is the rest of the cost of a search and of a start. Each worker computes its own starts (`ponytail:` share them between workers). Vanilla's per-chunk cost with structures was not measured, so there is no ratio against Java for chunks.

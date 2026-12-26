# Milestone: parallel regions

This is the prompt for the parallel regions milestone. It follows the roadmap entry "Region scope and parallel ticks" and the [scopes](../design/plugins.md#parallelism) design.

Status: implemented. The changes from this prompt are listed at the end, under "As built".

---

You are a senior Rust engineer. You build the parallel regions milestone of orewyn, on top of the benchmark tool milestone. Read `AGENTS.md`, `docs/design/` and the earlier milestone prompts in `docs/milestones/` first. The rules, checks and principles of earlier milestones still apply. This prompt adds to them and does not repeat them.

Goal: a game instance splits each world into regions, ticks the regions in parallel on a work-stealing pool, and gives the same result on 1 worker as on 16. Region-scope plugins run one copy for each region. Regions merge when players come near each other and split again when they stay apart. A plugin never sees a lock, and a replay recorded with one worker count plays back identically with any other.

Project context:

- The instance plugins milestone built the plugin host at instance scope. It calls plugins one after another in plugin-ID order, with a `ponytail:` note that parallel calls come in this milestone.
- The world plugins milestone built world scope: one copy for each world, the scope context, the `host:bus` message bus keyed by world handle, and the `host:players/message` contract that sends a player a system message. This milestone adds the region key to the scope context and the bus.
- The event pipeline milestone built the event pipeline: decide, resolve, apply, react. This milestone runs it inside the tick phases.
- The benchmark tool milestone built the benchmark tool, swarms of simulated players, the growth-curve gate and deterministic replay. This milestone uses all of them to prove speed-up and determinism.
- There are still no chunks, blocks, entities other than players, or movement validation. Players are spectators in a void world ([ADR 0020](../adr/0020-join-as-spectator-in-the-void.md)). Their positions are the only thing that places work in space, so they drive regions in this milestone.
- Hot reload comes with the hot reload milestone, so a scope change in this milestone needs a restart. The scope test harness for third parties comes with the Rust SDK milestone; this milestone builds the internal version its own tests need.

## Scope

In scope:

- Sections, regions, and the region map of each world.
- Region merge and split, with a merge buffer and a split delay.
- A store partition for each region. Entities move between partitions with stable IDs.
- Player positions from the client, as a host component.
- The four tick phases with barriers, on a work-stealing pool. A single-worker path with no pool.
- Different plugins in parallel, and instance-scope plugins on any free thread.
- Region scope for plugins: copies, scope context, routing of events, queries, contract calls and messages by region.
- Merge and split hooks for region-scope plugins.
- Queued contract calls across scopes, answered at the next barrier.
- The global task for work that is not regional: in this milestone, the player list.
- The `performance` preset.
- Deterministic ordering everywhere work crosses a thread, and checks that enforce it.

Out of scope:

- Sharding, shard borders, the network transport between instances.
- Sharing one plugin copy between regions on the same thread (the design allows it as a memory saving). Each region gets its own copy. `ponytail:` a copy pool with region affinity, when the memory benchmark shows the need.
- The WebAssembly job API for pure plugin jobs, and pool jobs for generation, lighting, pathfinding and saving. Nothing in this milestone submits a job. The pool is built so that jobs can join it later. (See open questions.)
- Interaction radii of real game features. Until redstone, entities and explosions exist, the merge buffer is a config value.
- Movement validation (the movement milestone). The edge trusts positions from the client in this milestone, with a `ponytail:` note.
- Hot reload and scope changes at run time (the hot reload milestone).

## Regions

Terms (add them to the glossary):

| Term | Meaning |
|---|---|
| Section | 8 × 8 chunks of one world: 128 × 128 blocks, all heights. Identified by world and section coordinates. |
| Region | A set of sections. One thread owns a region at a time. |
| Region key | A stable 64-bit ID of a region in its world. |
| Footprint | The sections that a player keeps active: every section that overlaps the player's simulation distance. |
| Merge buffer | The distance, in sections, under which two regions merge. |

Rules:

- A section is active while it is in a footprint. Later milestones add other reasons (loaded chunks, ticking entities); keep the cause a list, not a boolean.
- A region is a connected group of active sections, where sections connect when they are within the merge buffer of each other (Chebyshev distance in sections).
- Merge: at the start of each tick, before Simulate, the host merges any two regions that are now within the merge buffer. A merge never waits. Thus no interaction can cross a region border inside a tick, and Tier 1 holds.
- Split: when a region would fall apart into groups with a gap of at least the merge buffer, the host starts a timer. If the gap stays for `split-delay-ticks` (default 600, 30 seconds), the region splits at the start of the next tick. If the gap closes first, the timer resets.
- A region with no active sections closes at the start of the next tick. Its players have left.
- Keys are deterministic. A new region takes the next key from a counter in its world. A merged region keeps the lowest key of its parts. In a split, the group that holds the lowest section (by world, then x, then z) keeps the old key; the other groups take new keys in the order of their lowest sections.
- The region map is a function of the inputs only: positions and ticks. It never depends on worker count or timing.

Config:

```toml
[regions]
merge-buffer-sections = 1
split-delay-ticks = 600
```

- `merge-buffer-sections` must be at least 1. The config is refused otherwise.
- The merge buffer must be wider than the largest interaction in one tick. Record in the ADR why 1 section (128 blocks) is enough for this milestone and which later milestone must check it again (redstone, pistons, entities, explosions).

## Store and positions

- Each region owns a partition of the store. A partition holds the rows of the entities whose position is in the region's sections.
- An entity that crosses into another region moves at the start of the next tick, after merges and splits. Its ID and components do not change.
- New host component `host:player/position`: world, x, y, z, yaw, pitch. The edge writes it from the client's movement packets through a bounded channel, as the neutral type `PlayerMoved`. The last position in a tick wins. `ponytail:` no validation until the movement milestone.
- Only `orewyn-protocol` and `orewyn-edge` know the movement packets, as before.

## Tick phases

Each tick runs these steps. A barrier separates each phase. No phase starts before every region finished the one before.

0. Prepare (on the tick thread): drain the edge queues, apply cross-region messages in order, merge, split, close and move entities.
1. Simulate: regions run in parallel and raise events. In this milestone, region work is: pack query columns, apply position updates, raise the events that the event pipeline milestone defined for joins, leaves and moves.
2. Decide: each plugin copy decides on its batch. Different plugins run in parallel. Instance-scope and world-scope plugins run on any free thread.
3. Apply: regions resolve and apply in parallel. Writes apply in plugin-ID order inside each region.
4. React: handlers react. New actions queue for the next tick, or run after the current event chain as the event pipeline milestone defines.

Pool:

- A work-stealing pool with `workers` threads. Propose a crate (for example `rayon`) in the dependency ADR. Pin it.
- `workers = 1` runs every phase on the tick thread, with no pool, no channels between threads and no atomics on the hot path. This is the default on a 1-core machine.
- `workers = 0` (the default) means the number of available cores.
- Units of work are (region, phase) and (plugin copy, batch). The order in which the pool runs them must not change any result; only the time changes.
- Plugins start no threads (a rule of the instance plugins milestone). The kernel and the host start threads only through the pool. A clippy `disallowed-methods` rule enforces this (see Deterministic checks).
- The edge keeps its own tokio runtime for I/O. Encoding and compression stay on the I/O threads.

Config:

```toml
[tick]
workers = 0
```

## Region scope for plugins

- A plugin that declares `[scaling] safe = ["region"]` can run at region scope. Region-safe includes world-safe. The host refuses a scope the plugin does not declare, with a reason, as before.
- The admin sets the scope in the config: `[plugins."id"] scope = "region"`. The instance plugins milestone refused this with a reason that named this milestone; that refusal goes.
- `[plugins] preset = "performance"` sets every enabled first-party plugin that declares region-safe to region scope. An explicit `scope` for a plugin wins over the preset.
- The host makes one copy for each region, when the region opens, and drops it when the region closes or merges away.
- Each copy gets its scope context at start: the scope, the world key and the region key.
- Each copy receives the events and the query rows of its region only. The global task's events go to instance-scope copies only.
- A handle to an entity outside the copy's region returns the error `outside-region`. A region copy cannot read or write rows of another region.
- Contract calls route by handle: a call with a player, entity or world handle goes to the copy that owns it. A plugin that provides a contract with a function that has no routable handle is refused at region scope, with a reason that names the function.
- Messages: a copy sends a message to another copy of the same plugin by region key, through the `host:bus` contract (a region target beside the world handle). Messages arrive at the start of the next tick, sorted by (source world ID, source region key, sequence number). A message to a key that merged away goes to the region that absorbed it. A message to a key that no longer exists is dropped and logged. The payload and per-copy limits are the keys of the world plugins milestone under `[plugin-limits]`; region copies count against them like world copies.

Merge and split hooks (WIT, in a new host interface `host:scope/region-hooks`, all optional exports):

- On merge of B into A: the host calls `merge-out()` on B's copy, which returns bytes, then `merge-in(from: region-key, state: list<u8>)` on A's copy, then drops B's copy. With several parts, the host calls them in key order.
- On split of A into A and C: the host starts C's copy with its scope context, calls `split-out(into: region-key, sections: list<section>)` on A's copy, which returns bytes, then `split-in(from: region-key, state: list<u8>)` on C's copy.
- A plugin without the hooks loses the in-memory state of a copy that is dropped, and a new copy starts empty. Components always survive. Log this once per plugin at load, at info level.
- Hooks have the same deadlines as other calls. A trap in a hook loses that copy's state only; the merge or split still happens.
- Record in an ADR how these bytes relate to the save and restore hooks of the hot reload milestone, so that milestone can share one serialisation path.

Queued calls across scopes:

- A contract call from a region copy to an instance-scope or world-scope plugin does not run at once. The caller is suspended (Wasmtime async), and the call queues.
- At the next barrier, the host runs the queued calls of each callee one at a time, sorted by (caller scope key, caller plugin ID, call sequence). Then it resumes the callers in the same order. The calls finish in the same tick.
- If a resumed caller queues again, the barrier runs another round, up to `tick.max-call-rounds` (default 8). Over the limit, the remaining calls return an error and the host logs the plugins.
- Time spent suspended does not count towards the caller's deadlines.
- Calls between copies of the same scope in the same region run at once, as in the instance plugins milestone.

## Global task

- Work that is not regional runs as one global task on the tick thread between phases, never in parallel with itself. In this milestone: the player list (tab list adds and removes) and the status counts.
- Regions send it messages. They arrive in the same order as cross-region messages. There are no shared locks.
- Chat and scoreboards join the global task when their milestones add them.

## Determinism

- In a region, the order of work is fixed: entity-ID order for rows, plugin-ID order for writes, raise order for events.
- Across regions and plugins, every merge of results sorts by a stable key before it applies. No result depends on which thread finished first.
- Simulation code uses no hash map iteration. The kernel and the host use ordered maps or sorted vectors.
- Replay (the benchmark tool milestone) records the inputs of each tick. A replay recorded at one worker count plays back to the same outputs at any other.
- A run is a pure function of its inputs: config, plugins, seed, player inputs by tick. Only timing differs.

## Client-visible window

Tests assert what a client or an admin observes. Region layout shows through plugins:

- Test plugins read their scope context and tell each player their region key and their copy's tick count, through the `host:players/message` contract.
- The status sample (from the instance plugins milestone) can show the region of each player, for tests that need no join.
- An admin sees each merge and split in the log at info level, with the world, the keys and the tick.

## Crates and layout

No new crates. The work goes into existing crates, in small modules nested by topic:

| Crate | New modules |
|---|---|
| `orewyn-kernel` | `region/` (section, map, merge, split, keys), `partition/`, `tick/phases`, `tick/pool`, `global` |
| `orewyn-host` | `scope/region`, `scope/hooks`, `call/queue`, `bus/region` |
| `orewyn-plugin` | the `region` scope, the preset, the routable-handle check |
| `orewyn-model` | `PlayerMoved`, section and region key types |
| `orewyn-edge` | movement packets to `PlayerMoved` |

If `orewyn-kernel` grows past what the 250-line file rule can keep tidy, propose a split into a new crate and ask the owner first. Do not split without approval.

Deterministic checks (add to `cargo xtask check`, not to `AGENTS.md` text):

- `clippy.toml` in `orewyn-kernel` and `orewyn-host`: `disallowed-types` for `std::collections::HashMap` and `HashSet`, with the reason "simulation code must not iterate in hash order". A non-simulation use needs an `#[allow]` with a comment.
- `disallowed-methods` for `std::thread::spawn` and `std::thread::Builder::spawn` in `orewyn-kernel` and `orewyn-host`, except in the pool module.
- The determinism test (below) runs in `cargo xtask check`, at 1 and 4 workers, with a short scenario.

## Testing

Integration tests assert what a client or an admin observes. Use the test client and the swarm tool from the benchmark tool milestone. Use a short `split-delay-ticks` in tests.

Integration tests:

- No region-scope plugins and `workers = 1`: behaviour and benchmark numbers of the benchmark tool milestone are unchanged (within the gate margin).
- Two players far apart: each gets a different region key. One flies near the other: from the next tick, both get the same key.
- Split delay: the players fly apart. They keep one key until `split-delay-ticks` pass, then get two keys. A player who flies back in time keeps the region whole.
- Hysteresis: a player who crosses the buffer edge back and forth every tick causes no split.
- Keys: the same scenario always gives the same keys. A merged region keeps the lower key.
- Region copies: with three regions, a region-scope counter plugin has three copies, each counting only its own players. After a merge, one copy.
- Merge and split hooks: a plugin with hooks keeps its counts across a merge and a split. A plugin without hooks restarts from zero, and its component data survives.
- Refused scope: a plugin that does not declare region-safe, set to `scope = "region"`, is refused with a reason. A plugin with a contract function without a routable handle is refused, with the function named.
- Outside region: a region copy that uses a handle of a player in another region gets `outside-region`.
- Queued calls: region copies call an instance-scope counter plugin in the same tick. Every caller gets its answer in that tick, and the answers come in the documented order, at 1 and at 8 workers.
- Call rounds: a chain of queued calls longer than `max-call-rounds` returns errors past the limit; the instance continues.
- Messages: a copy sends messages to another region's copy. They arrive the next tick, sorted by source key and sequence. A message to a merged-away key arrives at the absorbing region.
- Bus limit: a region copy over the per-copy message limit gets an error; other copies are not affected.
- Player list: players in different regions all see each other in the tab list.
- Preset: `preset = "performance"` puts a first-party region-safe test foundation at region scope; an explicit `scope = "instance"` wins.
- Fault isolation: a trap in one region's copy does not stop other regions or disconnect any player.

Determinism tests:

- The same scripted swarm scenario at 1, 2, 4 and 8 workers gives identical client-visible outputs and identical replay hashes.
- A replay recorded at 8 workers plays back at 1 worker to the same outputs.
- Scope equivalence: a correct region-safe test plugin gives the same observable result at instance, world and region scope. A test plugin that wrongly declares region-safe (it keeps a count across regions in memory) gives a different result. This is the base of the scope test harness of the Rust SDK milestone.

Property tests:

- Region map: for any sequence of positions, at the start of every tick, no two active sections within the merge buffer are in different regions.
- Split delay: no region splits before its gap has lasted `split-delay-ticks`.
- Keys: the region map and keys do not depend on the order in which positions arrive within a tick.
- Message order: delivery order depends only on (source key, sequence), not on send timing.

Benchmarks (add to the gate of the benchmark tool milestone; record the numbers):

- Speed-up: N regions of CPU-bound region-scope test plugins, at 1, 2, 4 and 8 workers. The curve should be near linear while regions do not interact. Record it; no target yet.
- Overhead: one region at 1 worker against the benchmark tool milestone. The gate fails if it rises past the margin.
- Region map cost against players (10, 100, 1,000) spread and clustered. The curve must not be worse than linearithmic.
- Merge and split cost against region size.
- Queued call cost against callers in one tick.

Manual check: two real vanilla clients, far apart in the void, each see their own region key; one flies to the other and both see one key; after they part for 30 seconds, two keys again.

## Docs and decisions

- Update `docs/design/scopes.md` where this milestone makes the design concrete: footprints, keys, the prepare step, queued calls, the hooks.
- Add the new terms to `docs/glossary.md`.
- A guide section in `docs/guides/plugins.md`: scopes, the preset, workers, the region config.
- New config keys appear in `docs/reference/config.md` through `cargo xtask docs`.
- An ADR for each decision. At least: the section size and footprint, merge and split rules and keys, the pool crate, the single-worker path, queued calls and suspension, the merge and split hooks and their relation to the hot reload milestone, positions without validation, the clippy determinism rules, no copy sharing in this milestone.

## Acceptance criteria

This milestone is done when all of these are true:

- [ ] `cargo xtask check` passes, with the new deterministic checks and the short determinism test.
- [ ] With `workers = 1` and no region-scope plugins, behaviour is as in the benchmark tool milestone and the benchmark gate passes.
- [ ] Regions open, merge, split and close as specified, with deterministic keys. Merges happen before any tick in which the buffer is crossed.
- [ ] Ticks run in four phases with barriers on a work-stealing pool. Different plugins run in parallel.
- [ ] Region-scope plugins run one copy per region, see only their region, and route calls and messages by handle and key.
- [ ] Merge and split hooks keep plugin state; without hooks, only components survive.
- [ ] Queued calls across scopes finish in the same tick, in the documented order.
- [ ] The same scenario gives the same outputs and replay hash at 1, 2, 4 and 8 workers.
- [ ] No plugin failure in one region affects another region or disconnects a player.
- [ ] Only `orewyn-protocol` and `orewyn-edge` know Java packet types; the check still proves it.
- [ ] Docs, guides, reference and ADRs are updated as listed.
- [ ] Speed-up and overhead numbers are recorded in the report.

## How to work and report

Work in this order. Make each step work end to end before the next. Push each step to `main` as conventional commits; each commit passes `cargo xtask check`.

1. ADRs for sections, regions and the pool crate. The clippy determinism rules, with existing code fixed to pass them.
2. Player positions: movement packets to `PlayerMoved` to `host:player/position`.
3. The region map: sections, footprints, merge, split, keys, with property tests. No threads yet.
4. Store partitions and entity moves.
5. Tick phases with barriers on the single-worker path. The tests of the benchmark tool milestone still pass.
6. The pool. Different plugins in parallel. The determinism test at 1 and 4 workers.
7. Region scope: copies, scope context, routing, `outside-region`, the preset.
8. Merge and split hooks.
9. Queued calls across scopes and call rounds.
10. Messages across regions and the global task.
11. The rest of the tests, benchmarks, docs.

Ask before you change the scope, the acceptance criteria or the workspace layout. If ponytail challenges a requirement, record the challenge in the report and keep the requirement.

At the end, report: what works with test results; each acceptance criterion done or not; each change from this prompt with its reason; problems, failed approaches and open questions; the speed-up and overhead numbers.

## Decisions on the open questions

The owner delegated these answers on 2026-12-20. Record each in an ADR.

1. Job API: deferred. Neither the WebAssembly job API nor pool jobs are built in this milestone. The first milestone with a real job (lighting or generation in the overworld milestone) builds them on this pool.
2. Copy sharing: deferred. Each region gets its own copy. Sharing comes when the memory benchmark shows the need.
3. Queued calls: the caller is suspended until the barrier (Wasmtime async), as this prompt specifies. No pending-result API.
4. Merge buffer: 1 section is the default of this milestone. Each later milestone that adds an interaction across blocks (entities in the entities milestone, combat and explosions in the combat milestone, redstone and pistons in the redstone milestones) declares its radius in one tick and checks that the buffer is wider, with a test.
5. Earlier prompts: this prompt follows the `host:bus` and `host:players/message` contracts of the world plugins milestone, the event pipeline and the replay of the benchmark tool milestone. If those prompts change, update this one.

## As built (changes from this prompt)

- Queued calls do not use Wasmtime async. Calls between scopes run in a fixed order (region key, plugin ID, call), by putting the plugins that can reach each other in one lane; the round limit counts calls of one caller in a tick. Upgrade path: Wasmtime async ([ADR 0068](../adr/0068-queued-calls-run-in-the-documented-order.md)).
- Phases run as lanes on the pool and apply their writes after the phase ([ADR 0073](../adr/0073-lanes-and-snapshot-phases.md)). Apply runs on the tick thread.
- Regions are logical partitions (membership), not separate stores ([ADR 0072](../adr/0072-regions-are-partitions-by-membership.md)).
- A group of sections within the merge buffer of a region it came from stays in that region; one that jumped further opens a new region at once ([ADR 0065](../adr/0065-region-merge-split-and-keys.md)).
- The status ping shows no region; the player list is the global task at instance scope.
- Extra config key `regions.simulation-distance-chunks` (default 2).
- "First-party" for the performance preset means a `foundation` ([ADR 0075](../adr/0075-the-performance-preset.md)).
- The benchmark tool gained `spread` and `instance.extra`, and region scenarios.


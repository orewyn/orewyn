# Scopes and parallelism

Status: instance and world scope exist since 0.0.3 ([plugins](plugins.md)). Region scope, regions, parallel ticks and the merge and split hooks exist since 0.0.6 ([ADR 0064](../adr/0064-sections-and-footprints.md) to [ADR 0075](../adr/0075-the-performance-preset.md)). Parts of this design still ahead are marked.

Each plugin runs once per instance by default. A plugin can declare that it is world-safe or region-safe. The admin can then split it into more copies.

| Scope | Copies | Requirement | Typical use |
|---|---|---|---|
| Instance (default) | 1 per instance | None | Simple plugins. Any in-memory state. |
| World | 1 per world | World-safe: no in-memory state across worlds | Minigames: 1 copy per match world |
| Region | 1 per region | Region-safe: state per region or in components; no access outside its region | Heavy foundations in one large world |

```toml
[plugins."vanilla:lighting"]
scope = "region"

[plugins."acme:bedwars"]
scope = "world"
```

Scope rules:

- Region-safe includes world-safe.
- The host refuses a scope that the plugin does not declare.
- First-party foundations declare region-safe. A "performance" preset sets them to region scope.
- Each region has its own copy. Sharing one copy between regions on a thread is a later memory saving ([ADR 0074](../adr/0074-no-copy-sharing-and-no-job-api.md)).
- Contract calls to a world or region copy route by handle (player, entity, block, world). A function with no routable handle is instance scope only.
- Each copy receives the events of its world or region only.
- A scope change is a hot reload. Private plugin state must have a world or region key.
- The SDK test harness runs a scenario at instance scope and at each declared scope. Different results mean that the declaration is wrong.

Plugin state and messages:

- A plugin can hold in-memory state at any scope.
- Each copy gets its scope context at start and at each scope change: the scope, and the world or region key.
- Copies of one plugin communicate through the host message bus. A message goes to a copy by its world or region key.
- Messages arrive at the next tick boundary, in a fixed order.
- When regions merge or split, the host calls the merge and split hooks of the plugin. A region-scope plugin with no hooks can keep state only in components.
- Copies can also share state through components or cluster services.

Parallelism:

- Regions tick in parallel on a work-stealing thread pool. With 1 core, there is 1 worker and no lock cost.
- Different plugins run in parallel.
- Heavy jobs run as pool jobs: compression, pathfinding, loading, saving. Generation and lighting run on threads beside the ticks ([ADR i1505](../adr/i1505-chunks-are-made-beside-the-ticks.md)).
- I/O threads encode and compress packets.
- Plugins cannot start threads. The job API for pure jobs is a later step ([ADR 0074](../adr/0074-no-copy-sharing-and-no-job-api.md)).
- Global work (chat, player list, scoreboards) runs as one global task. Regions send it async messages. There are no shared locks.

Tick phases. A barrier separates each phase.

1. Simulate: regions run in parallel and raise events.
2. Decide: each plugin copy decides on its batch. Different plugins run in parallel. Instance-scope plugins run on any free thread.
3. Apply: regions resolve and apply in parallel.
4. React: handlers react.

Contract calls from a region to an instance-scope plugin run in one documented order: by world, region key and plugin ID of the caller, then by call. The host gives that order by running the plugins that can reach each other in one lane ([ADR 0068](../adr/0068-queued-calls-run-in-the-documented-order.md), [ADR 0073](../adr/0073-lanes-and-snapshot-phases.md)). A caller that makes more than `tick.max-call-rounds` calls in one tick gets the error `call-rounds` for the rest. Plugins need no locks.

In 0.0.6 the phases are prepare (on the tick thread: positions, merges, splits, region copies), decide, apply (on the tick thread) and react. Each phase reads a snapshot and applies its writes after it ends, in plugin-ID order, so a phase gives the same result on one worker and on many.

Regions:

- A region is a set of sections. A section is 8 × 8 chunks.
- Two regions merge when they come nearer than a buffer. The buffer is wider than the largest interaction in one tick: redstone, pistons, entities, explosions.
- A region splits only after a gap stays for about 30 seconds. This prevents repeated merges and splits.

Determinism:

- In a region, the order of work is fixed.
- Messages across regions apply at the start of the next tick. The host sorts them by source region and sequence number.
- In one instance, regions merge and split as players move. Across instances, shard borders are fixed.

Region details (0.0.6):

- A section is 8 × 8 chunks (128 blocks). A player keeps the sections of its footprint active: the chunks within `regions.simulation-distance-chunks` (default 10, vanilla's `simulation-distance`; [ADR i0794](../adr/i0794-settings-of-the-worlds.md)). Positions come from the move packets; only a world with physics checks them ([ADR 0199](../adr/0199-movement-validation-behind-the-movement-event.md)). A loaded redstone circuit that reaches into a footprint keeps its other sections active too ([ADR i0236](../adr/i0236-circuit-sections-are-active.md)).
- Regions merge at once and split after `regions.split-delay-ticks` (default 600) with the keys of [ADR 0065](../adr/0065-region-merge-split-and-keys.md). A player that is moved further than the merge buffer opens a region at once; a player that walks away makes a gap and a delayed split.
- A region is a partition of the world by membership ([ADR 0072](../adr/0072-regions-are-partitions-by-membership.md)). A region copy gets the rows and events of its region only.
- A handle of another region returns `outside-region`. A message to a region key goes to the copy of the same plugin in that region; one to a key that merged away goes to the region that took it over; one to a key that no longer exists is dropped and logged.
- The merge and split hooks pass the plugin's own bytes ([ADR 0069](../adr/0069-merge-and-split-hooks.md)).
- `tick.workers` (default 0, the cores; 1 runs without a pool, [ADR 0067](../adr/0067-the-single-worker-path.md)). A replay recorded with one worker count plays back with any other.
- `[plugins] preset = "performance"` puts first-party (foundation) plugins that declare region-safe at region scope; an explicit `scope` wins ([ADR 0075](../adr/0075-the-performance-preset.md)).
- The global task (player list, server list counts) stays at instance scope and counts all regions.


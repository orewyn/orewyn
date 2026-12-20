# Scopes and parallelism

Status: instance and world scope exist since 0.0.3 ([plugins](plugins.md)). Region scope, parallel ticks and the merge and split hooks come in 0.0.6. World copies run one after another on the tick thread, in plugin-ID order and then world-ID order. Each world is a partition of the store, so 0.0.6 can split a world into regions without a change to the plugin API ([ADR 0034](../adr/0034-worlds-as-store-partitions.md)).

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
- The host can share one copy between regions on the same thread. This decreases memory.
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
- Heavy jobs run as pool jobs: generation, lighting, compression, pathfinding, saving.
- I/O threads encode and compress packets.
- Plugins cannot start threads. They send pure jobs to the host job API.
- Global work (chat, player list, scoreboards) runs as one global task. Regions send it async messages. There are no shared locks.

Tick phases. A barrier separates each phase.

1. Simulate: regions run in parallel and raise events.
2. Decide: each plugin copy decides on its batch. Different plugins run in parallel. Instance-scope plugins run on any free thread.
3. Apply: regions resolve and apply in parallel.
4. React: handlers react.

Contract calls from a region to an instance-scope plugin queue. The plugin answers them at the next barrier in the same tick. Plugins need no locks.

Regions:

- A region is a set of sections. A section is 8 × 8 chunks.
- Two regions merge when they come nearer than a buffer. The buffer is wider than the largest interaction in one tick: redstone, pistons, entities, explosions.
- A region splits only after a gap stays for about 30 seconds. This prevents repeated merges and splits.

Determinism:

- In a region, the order of work is fixed.
- Messages across regions apply at the start of the next tick. The host sorts them by source region and sequence number.
- In one instance, regions merge and split as players move. Across instances, shard borders are fixed.

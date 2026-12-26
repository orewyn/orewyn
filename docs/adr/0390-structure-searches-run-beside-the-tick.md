# 0390. Structure searches run beside the tick and answer as the database does

Status: accepted

## Context

The structures milestone asks for `nearest(world, structure, position, radius)` as a host service; [ADR 0168](0168-structure-data-in-chunks-and-the-lookup.md) left it until a user existed. A search takes up to 36 ms on the recorded set ([ADR 0215](0215-a-structure-search-asks-for-a-start-point.md)), more for the first search of a seed, which loads its generator. A tick is 50 ms and a plugin's hard deadline is 20 ms, so a call that searches inside the tick would cost the tick of every player and could trap the plugin.

## Decision

- `host:structures/query.nearest` (permission `host:structures/read`) checks the arguments and returns a ticket. One thread of the instance runs the searches in order, with its own generator, and the answer reaches the copy that asked in a later tick as a message from `host:structures`, the way a database reply does ([ADR 0241](0241-the-database-is-a-host-service.md)). The SDK gives `ctx.locate_structure` and `#[orewyn::located]`. The answer is an input of the tick, so a replay records it and searches nothing.
- The search is `WorldGenerator::locate_structure`, so the host knows no vanilla type and another generator can offer its own structures. The default says that the generator has none. A generator by a plugin has none: the contract `orewyn:world-gen/api` has no search.
- The work limit: the radius is at most 100 placement cells (the radius of `/locate`), x and z are within the world border, a structure ID is at most 256 bytes, and a plugin has at most 4 searches open. The kernel counts them and not the host, so a replay answers each call as the recorded run did.

The six questions of the [security standards](../design/security.md#before-you-merge-a-change):

1. Largest input: the limits above, checked before the job is queued. A search looks at no more than (2 × 100 + 1)² cells for each structure set; strongholds have 128 positions.
2. One plugin pays with its own 4 open searches. Searches of all plugins share one thread, so a plugin with long searches delays the answers of others, never the tick.
3. No wait: the call does not block, and the queue refuses when full.
4. The arguments cannot panic the host (checked ranges, a length-checked position). The position and the name are unit tested; the search is held to 397 answers of the vanilla server.
5. No config key. The permission is one that the admin approves like any other.
6. No log line holds anything of a player.

## Consequences

A plugin gets its answer one tick or more later, and keeps the ticket to match it. `/locate` and eyes of ender (chat and commands milestone) use the same trait call. All three vanilla dimensions can be searched ([ADR 0350](0350-structure-starts-in-the-nether-and-the-end.md)); a structure that a dimension cannot have answers that there is none.

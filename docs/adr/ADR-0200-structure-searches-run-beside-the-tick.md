# ADR-0200. Structure searches run beside the tick

## Context

A structure search can take longer than a plugin's hard deadline and much of a tick.

## Decision

- `host:structures/query.nearest` (permission `host:structures/read`) checks the arguments and returns a ticket. One thread of the instance runs the searches in order, and the answer reaches the copy that asked in a later tick as a message from `host:structures`, the way a database reply does ([ADR-0171](ADR-0171-the-database-is-a-host-service.md)). The SDK gives `ctx.locate_structure` and `#[orewyn::located]`.
- The answer is an input of the tick, so a replay records it and searches nothing.
- The search is `WorldGenerator::locate_structure`, so the host knows no vanilla type. The default says that the generator has no structures ([ADR-0558](ADR-0558-plugin-generators-answer-searches.md)).
- Limits: the radius is at most 100 placement cells, x and z are within the world border, a structure ID is at most 256 bytes, and a plugin has at most 4 searches open. The kernel counts them, so a replay answers each call as the recorded run did. No log line holds anything of a player.

## Consequences

A plugin gets its answer one tick or more later, and keeps the ticket to match it. Searches of all plugins share one thread, so a plugin with long searches delays the answers of others, never the tick.

# ADR-0798. Plugins read who rides what

## Context

`mount` and `dismount` of [ADR-0768](ADR-0768-plugins-mount-and-dismount-entities.md) answer nothing, and `ctx.riding` reads only what a player sits on. A plugin that provides `ride` cannot answer as vanilla does.

## Decision

- `host:entities/any` has `riding` by UUID, under the same permission. It gives the world, the vehicle and the riders of a player or an entity.
- It reads what the last tick left, as `tags` does. The kernel publishes it only once a plugin imports the call, and writes only what changed.
- The answer is text, one `key=value` line each, as `riding` of `host:clients/read` is.

## Consequences

- A read in the tick of a mount or dismount still has the old seats.
- A boat is named as a vehicle, but a `riding` of its UUID answers nothing: `any` acts on no boat.
- The map has a row for each player and entity, so a plugin that imports the call costs memory in proportion to them.

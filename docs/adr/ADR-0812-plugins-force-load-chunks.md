# ADR-0812. Plugins force load chunks as `/forceload` does

## Context

A plugin that provides a command such as `forceload` needs chunks that are saved, can be listed and are not limited. The chunks that `keep-chunk` holds are the plugin's own: temporary, unlisted and at most 256 ([ADR-0368](ADR-0368-world-and-chunk-events.md)).

## Decision

- `add-forced-chunk` and `remove-forced-chunk` of `host:worlds/manage` change the forced tickets of a world, the ones that `/forceload` holds ([ADR-0321](ADR-0321-chunk-tickets.md)). `forced-chunks` of `host:worlds/read` lists them.
- A forced chunk belongs to the world, not to the plugin that asked. It is saved with the world, stays when the plugin is disabled or removed, and `/forceload` and every plugin see and remove it.
- It has no limit, as `/forceload` has no limit for all its commands together.
- `keep-chunk` stays as it is.

## Consequences

A plugin with `host:worlds/manage` can make the instance keep any number of chunks, also after it is removed. The admin removes them with `/forceload`.

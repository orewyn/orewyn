# ADR-0204. Read-only worlds

## Context

An admin wants a persistent world, such as a lobby, that players can change while the instance runs and that is never written to disk.

## Decision

A world takes `read-only = true`. The instance opens its storage through `open-read-only`, the call that templates use ([ADR-0168](ADR-0168-templates-in-config-and-read-only-storage.md)), and calls neither `save` nor `world-ready`.

- The kernel never saves the world. A chunk that changed (a block, a block entity or its light) stays in memory; the others unload and load again from the save or the generator.
- The player store of a read-only default world reads and never writes, and so does the time of a read-only world.
- The world must exist. `orewyn upgrade` refuses it, and worlds that share a `path` must all be read-only or none.
- Slime and Polar open read-only too.

A storage wrapper that drops saves is rejected: the kernel would take a changed chunk as saved, unload it and load the old one again.

## Consequences

Changes last until the instance stops. Memory grows with the number of changed chunks and has no limit of its own. Plugin state and the plugin database are outside the flag.

# 0450. Read-only worlds

Status: accepted

## Context

An admin wants a persistent world, such as a lobby, that players can change while the instance runs and that is never written to disk.

## Decision

A world takes `read-only = true`. The server opens its storage through `open-read-only`, the same call that templates use ([ADR 0223](0223-templates-in-config-and-read-only-storage.md)), and calls neither `save` nor `world-ready`.

- The kernel never saves the world. A chunk that changed (a block, a block entity or its light) stays in memory; the others unload and load again from the save or the generator.
- The player store of a read-only default world reads and never writes, and the time of a read-only world is read and never written.
- The world must exist. `loam-server upgrade` refuses it, and worlds that share a `path` must all be read-only or none.
- Whole-world formats (Slime, Polar) open read-only too.

Rejected: a storage wrapper that drops saves. The kernel would take a changed chunk as saved, unload it, and load the old one again when a player came back. Rejected: an empty world for a path that does not exist, because a typing error would then look like a new world.

## Consequences

Changes last until the instance stops. Memory grows with the number of changed chunks and has no limit of its own. Plugin state and the plugin database are outside the flag.

# i1288. A creeper's fuse counts in its mind

Status: accepted

## Context

A creeper swells beside its target and explodes. Its choice to swell is a goal, its fuse counts each tick, and the explosion, flint and steel and what clients see are the kernel's.

## Decision

- The mind counts the fuse and says when it turns and when it ends (`MobAction::fuse`). The kernel tells the clients and explodes.
- A creeper is a monster ([ADR i1284](i1284-a-monster-s-target-is-its-anger.md)). `Monster::alerts` says whether one that is hurt calls its kind, and `NativeMobs::swells` which mobs are told whether they see their target.
- An explosion names the mob that caused it, which its own blast spares.
- A ray of an explosion that only ends on a face of a block is not stopped by it, as vanilla's `AABB.clip`. Without this a blast on a floor sees only part of what stands there.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change): no new input, listener, queue, config key or host import. A creeper costs one ray a tick while it has a target.

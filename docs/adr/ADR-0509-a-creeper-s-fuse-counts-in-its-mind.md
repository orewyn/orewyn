# ADR-0509. A creeper's fuse counts in its mind

## Context

A creeper's choice to swell is a goal and its fuse counts each tick, while the explosion, flint and steel and what clients see are the kernel's.

## Decision

- The mind counts the fuse and says when it turns and when it ends (`MobAction::fuse`). The kernel tells the clients and explodes.
- A creeper is a monster ([ADR-0508](ADR-0508-a-monster-s-target-is-its-anger.md)). `Monster::alerts` says whether a hurt one calls its kind, and `NativeMobs::swells` which mobs are told whether they see their target.
- An explosion names the mob that caused it, which its own blast spares.
- A ray of an explosion that only ends on a face of a block is not stopped by it, as vanilla's `AABB.clip`; without this a blast on a floor sees only part of what stands there.

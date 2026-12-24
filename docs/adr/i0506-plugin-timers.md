# i0506. Plugin timers are named and held by the host

Status: accepted

## Context

A plugin that runs code later or on a repeat had to count ticks in a `#[orewyn::tick]` system. That needs a query, calls the copy every tick, and loses the pending work at a reload or a trap unless the plugin saves it.

## Decision

The host contract `host:schedule/timers@0.1.0`, with a permission of the same name, holds named one-shot or repeating timers and delivers a due one to the copy like a bus message. The name identifies the timer and carries its data; scheduling it again replaces it, and a repeat of the same name and period keeps its ticks. A timer is owned by plugin and world (the instance at instance scope), not by region: players and entities move between regions without a merge or a split, so a timer held by one region copy would miss them. Every region copy of the world is told, and a handler acts only on what is in its copy. Timers are dropped when the world unloads, the plugin is disabled or removed, or a reload changes its scope, and they are not kept across a restart. A plugin has at most 1024 pending timers in a world, a name at most 256 bytes.

Rejected:

- Timers held by the SDK, which the host only wakes: they die with the copy unless the plugin saves them.
- Numeric IDs: they collide when regions merge, and pile up when `start` schedules again after a restart of the copy.

## Consequences

Timers survive a hot reload and a trap with no save and restore hooks, and a copy with nothing due is not called. New code must understand the names that old code scheduled. Scheduling a one-shot name again restarts its delay. At region scope a timer about no one runs in every region copy. Calls are committed between ticks in the order of the calling region, so that replays do not depend on threads. A one-shot with no copy to run in waits for one. A reload that changes which worlds a plugin selects keeps the timers of the deselected worlds, which wait or skip until the world is selected again. A staged reload that rolls back keeps what its `start` scheduled. A plugin that needs timers across an instance restart must store them itself.

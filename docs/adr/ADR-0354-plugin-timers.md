# ADR-0354. Plugin timers are named and held by the host

## Context

A plugin that counts ticks itself needs a query, is called every tick, and loses the pending work at a reload or a trap.

## Decision

The host contract `host:schedule/timers`, with a permission of the same name, holds named one-shot or repeating timers and delivers a due one to the plugin as a message. The name identifies the timer and carries its data; scheduling it again replaces it, and a repeat of the same name and period keeps its ticks. A timer is owned by its plugin. Timers are dropped when the plugin is disabled or removed, and are not kept across a restart. A plugin has at most 1024 pending timers, and a name is at most 256 bytes. Calls are committed between ticks in the order of owner and name, so that replays do not depend on threads.

Rejected: timers held by the SDK, which die with the instance of the plugin, and numeric IDs, which pile up when `start` schedules again after a restart.

## Consequences

Timers survive a hot reload and a trap with no save and restore hooks. New code must understand the names that old code scheduled. Scheduling a one-shot name again restarts its delay. A staged reload that rolls back keeps what its `start` scheduled.

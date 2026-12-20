# 0083. A reload is applied at the tick boundary and rolls back as a whole

Status: accepted

## Context

A reload must not miss a tick, and one that cannot succeed must change nothing.

## Decision

- Off the tick thread the watcher checks the set, compiles and links the new code ([ADR 0076](0076-the-reload-trigger-and-reload-sets.md)). Instances of the new copies are made at the boundary, because a store belongs to the thread that fills it and an instance can start only with its state.
- At the start of the next tick (after the previous tick completed), the kernel runs step 4 for each plugin in plugin-ID order: `save` on each old copy, migrations, a new copy with `restore`. The old copies stay live.
- If every step succeeded and the time spent is under `plugin-reload.budget-ms` (default 25, half a tick), the kernel swaps: new copies, migrated columns, manifests, graph, catalog and bands go live and the old copies drop.
- Otherwise it drops the new copies and the migrated columns. The log names the plugin, the step and the reason; over budget it names the slowest step. The same files are not retried.
- Each hook call has the usual soft and hard deadlines, so a looping `restore` or `migrate` ends at the hard deadline and counts as a step failure.
- Contract calls, events and bus messages wait in kernel queues, so they reach the new copy at the next tick, once.

## Consequences

The reload pause is part of one tick: with the budget under 50 ms a tick that applies a reload can still be on time. The benchmark records the pause against state size and rows.

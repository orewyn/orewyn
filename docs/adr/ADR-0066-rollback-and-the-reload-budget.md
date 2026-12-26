# ADR-0066. Apply a reload at the tick boundary, all or nothing

## Context

A reload must not miss a tick, and one that cannot succeed must change nothing.

## Decision

- Checking, compiling and linking happen off the tick thread. The new copies are made at the boundary.
- At the start of the next tick, in plugin-ID order, the kernel saves each old copy, migrates, and starts each new copy with `restore`, while the old copies stay live.
- If every step succeeds in under `plugin-reload.budget-ms` (default 25), the new copies, columns, manifests, graph, catalog and bands go live and the old copies drop. Otherwise the new ones are dropped, the log names the plugin, step and reason (over budget, the slowest step), and the same files are not retried.
- Each hook call has the usual soft and hard deadlines, and passing the hard one fails the step.
- Contract calls and events wait in kernel queues and reach the new copy once.

## Consequences

The reload pause is part of one tick.

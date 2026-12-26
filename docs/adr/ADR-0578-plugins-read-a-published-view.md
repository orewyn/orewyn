# ADR-0578. Plugins read a published view

## Context

A handler that runs beside the tick has to read one consistent state for as long as it needs, without holding up the tick.

## Decision

- The kernel publishes a view: the tables that plugins read, as they stand. It publishes after each tick, after what it applies between ticks, and, while plugins run inside the tick, before it calls them. A table that did not change is the same value in both views, and when none changed, nothing is published.
- Each table is behind `Arc` (`kernel::worlds::Table`). Large tables are persistent maps (`imbl`). Publishing copies one pointer for each table.
- A view is a `Worlds` of its own with the queue of the live one. The host answers a read-only function of a host contract from the view and everything else from the live worlds, so a write reaches the kernel.
- All reads of one call come from one view. `host:views/read` gives its number, moves to the newest (`latest`) and keeps one across calls (`keep`). The newest view is swapped with `arc-swap`, so no reader holds a lock that the tick takes.
- `host:schedule/timers.after-applied` tells a plugin, as a timer does, when a view shows what it wrote.
- A view is freed when its last reader lets it go. Every 20 ticks the kernel counts the chunks that only a kept view holds; over `plugin-limits.view-memory-mib` the plugin reads the newest view from then on and is told by the name that it gave to `keep`.

## Consequences

- Entities are published at the end of a tick only, so a view published between ticks shows the changed blocks and the entities of the last tick, and `after-applied` tells at the end of a tick.
- A write never shows in the call that made it.
- Handles are not part of a view: in a kept view, the handle of a player who left or of a world that unloaded does not work.
- A plugin's settings files, its database and the progress of players are read as they are now, not from the view.
- Components reach plugins through queries, which the kernel packs when it calls them, not through the view.
- A chunk that a view holds is copied when the kernel next changes it ([ADR-0169](ADR-0169-copy-on-write-chunks.md)).
- The memory count of a kept view covers chunks only.

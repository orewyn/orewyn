# i1594. Plugins read a published view

Status: accepted

## Context

What plugins read sat in tables behind locks that the tick also takes. Plugins are to run beside the tick ([#1595](https://github.com/orewyn/orewyn/issues/1595)): a handler then has to read one consistent state for as long as it needs, without holding up the tick.

## Decision

- The kernel publishes a view: the tables that plugins read, as they stand. It publishes after each tick, after what it applies between ticks, and, while plugins run inside the tick, before it calls them. A table that did not change is the same value in both views, and when none changed, nothing is published.
- Each table is behind `Arc` (`kernel::worlds::Table`). Large tables are persistent maps (`imbl`), so that a change copies the path to what changed and not the table. Publishing copies one pointer for each table.
- A view is a `Worlds` of its own with the queue of the live one. The host answers a read-only function of a host contract from the view and everything else from the live worlds, so the code that reads is the same and a write reaches the kernel.
- All reads of one call come from one view. `host:views/read` gives its number, moves to the newest (`latest`) and keeps one across calls (`keep`). The newest view is swapped with `arc-swap`, so no reader holds a lock that the tick takes.
- `host:schedule/timers.after-applied` tells a plugin, as a timer does, when a view shows what it wrote.
- A view is freed when its last reader lets it go. Every 20 ticks the kernel counts the chunks that only a kept view holds; over `plugin-limits.view-memory-mib` the plugin reads the newest view from then on and is told by the name that it gave to `keep`.

## Consequences

- Entities are published at the end of a tick only, so a view published between ticks shows the blocks that changed and the entities of the last tick, and `after-applied` tells at the end of a tick.
- A handler sees one state, whatever the instance does meanwhile. A write never shows in the call that made it, as before.
- Handles are not part of a view: in a kept view, the handle of a player who left or of a world that unloaded no longer works.
- A plugin's own settings files, its database and the progress of players are read as they are now, not from the view.
- Components reach plugins through queries, which the kernel packs when it calls them, and not through the view.
- A chunk that a view holds is copied when the kernel next changes it, as copy-on-write chunks already are ([ADR 0224](0224-copy-on-write-chunks.md)).
- The count of a kept view's memory covers chunks only, which are nearly all of it.

# 0681. Plugins edit loot tables through keyed edits

Status: accepted

## Context

Plugins must add and change loot tables ([loot and stations milestone](../milestones/loot-and-stations.md)). There are over a thousand tables, a change must survive a plugin's hot reload without piling up, and two plugins often add to one table. A decision of an event names fields with fixed merge rules; a table is a tree, and none of those rules fits it.

## Decision

- The host raises `orewyn:loot/load`, an event without fields, in the first tick and after each reload. Instance-scope plugins react to it.
- A plugin edits with the host contract `host:loot/tables` (permission `host:loot/write`): `set` adds or replaces a whole table, `add-pool` appends a named pool. `vanilla` reads a table without any edit, and `roll` rolls one with a seed and no context.
- The host keeps the edits of each plugin apart, keyed by table and pool name. A table is vanilla's, or the whole table of the plugin whose ID sorts last, followed by the pools of every plugin in the order of plugin ID and pool name.
- A reload drops the edits of the plugins it changes and raises the event again. A trap keeps them.
- `vanilla` returns no plugin's edit, so doing an edit again gives the same result.
- A table from a plugin is untrusted. It is parsed as strictly as vanilla's data; the JSON of one edit is at most 64 KiB and a plugin keeps at most 1024 edits; one roll makes at most 4096 pool rolls, and a stack is split from at most 4096 items.
- The tables are read before the first tick when a plugin asks for `host:loot/write`, else on the first use. Changed by [ADR i0891](i0891-loot-tables-are-read-before-the-first-tick.md): they are always read before the first tick.

## Consequences

The result does not depend on the order in which plugins run. A plugin cannot edit another plugin's change, or take single entries out of a table: it replaces the table. `events.rank` does not order the edits. World- and region-scope plugins can call the contract but do not get the event.

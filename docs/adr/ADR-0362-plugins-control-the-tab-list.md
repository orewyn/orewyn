# ADR-0362. Plugins control the tab list

## Context

Plugins need to change the header, footer and player entries at any time, for everyone or one viewer, and vanilla's list has to come back when the plugin stops.

## Decision

- `host:display/write` has `tab-header`, `tab-header-all`, `tab-entry` and `tab-entry-for`. No new contract or permission: they only change what a client shows.
- The kernel keeps what each plugin set, and each tick tells every client what differs from what it was told last. A plugin's call replaces its own earlier one.
- Over the plain list come, in this order: what plugins set for everyone, then what they set for the viewer; within each, the last call wins field by field. The header of the join event lies under both.
- A plugin that stops, because a reload removes it or after its traps, takes its changes with it, also those of the tick that stopped it. A reload that only replaces its code keeps them.
- An entry ends when its player or viewer leaves. A header set for everyone also reaches those who join later.

## Consequences

A plugin does not have to repeat its calls for players who join, except for per-player entries. The kernel holds at most one entry for each plugin, viewer and player, and each text is at most 32767 bytes. A player cannot be named or ordered before it joins. NPCs and players of other proxies are not covered.

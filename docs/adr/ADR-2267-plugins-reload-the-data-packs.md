# ADR-2267. Plugins switch and reload the data packs

## Context

[ADR-0708](ADR-0708-data-packs-give-what-vanilla-reloads.md) lets the core read data packs and says that a reload reads them beside the ticks. Vanilla's `/reload` and `/datapack` are plugin work, so a plugin needs both.

## Decision

- The host contract `host:data-packs/manage`, with a permission of its own, lists the packs and reloads them. A reload takes an optional list of the packs that are on, the lowest first. Switching a pack is a reload with another list, and there is no call that only switches.
- A reload builds everything on a thread of its own, with the readers of the start: the registries' tags, items and recipes, loot tables, advancements, functions and facts. The kernel switches to it at the end of one tick and tells online players the tags, their recipe books and their advancements.
- The edits of plugins are kept by the books that hold them, and are built again on the new content. A recipe or an advancement of a plugin that names something that the new content lacks is left out, with a warning, and the others stay.
- A player who joins after a reload is sent the new tags again in play.
- `level.dat` is written before anything is switched, and only when a list was given. If it cannot be written, or the packs cannot be read as a whole, the old content stays.
- The answer goes to the plugin that asked, in a later tick. One reload runs at a time.

## Consequences

- The built-in block behaviour, mob spawning and world generation keep the tags of the start until a restart.
- A replay does not read the packs again, so it can differ from the recorded run after a reload.
- The recipes of plugins are built again inside the tick that switches.

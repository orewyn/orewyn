# ADR-0673. What the tick changes is read from the view

## Context

A call that runs beside the tick has to see one state, and a recording keeps only the number of the view that it read ([ADR-0653](ADR-0653-a-recording-keeps-when-plugins-read-and-changed.md)). [ADR-0578](ADR-0578-plugins-read-a-published-view.md) leaves the settings files of plugins out of the view.

## Decision

- The view holds the plugin folders and the facts about the running instance. A plugin that a reload adds gets, for `init` and `start`, a view that has its folder, and stays on it when it asks for the newest.
- `host:settings/write` `add` says whether the view of the call lacks the key. The kernel checks the file again when it writes it.
- `host:menus` `slot-items` is a read: it is answered from the view, and decide may call it.
- `host:inventory` `set`, `set-container` and `clear-container` compare each slot with what the view of the call shows, and leave a slot that no longer holds it.
- `host:loot/tables.roll-fishing` draws from random sequences of the calling plugin in that world, seeded as the world's are. The tick draws from the world's own, so no call moves them under it.
- What `host:data` reads of a player comes from the player's file, for a player who is offline too, so it is not part of a view. A recording keeps the answer of each such read, as ADR-0653 says for what is read beside the views.

## Consequences

- A change of a settings file shows in the next view, and in a kept view not at all.
- The catches of a plugin and of the game in one world follow the same sequence, each at its own place in it. So do the catches of two plugins.
- The tick time is a fact of the instance, so most ticks publish a view even when nothing else changed.
- Two reads of one player's values in one call can differ.

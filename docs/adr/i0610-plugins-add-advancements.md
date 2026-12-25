# i0610. Plugins add advancements, and a function reward is an event

Status: accepted

## Context

Plugins add advancements that the client shows and that complete from the same deeds as vanilla's. The catalogue is immutable and a player's progress refers to it by index, yet plugins load, reload and go while players are online. A vanilla advancement may reward a function, a script of commands in a data pack, which orewyn does not have: what a plugin does is code.

## Decision

- The host raises `orewyn:advancement/load` beside `orewyn:loot/load`, in the first tick and after each reload. A plugin adds with `host:advancements/tree` (permission `host:advancements/write`), in the JSON of a data pack, as loot tables are edited ([ADR 0681](0681-plugins-edit-loot-tables-through-keyed-edits.md)).
- The host keeps the advancements of each plugin apart. Of two plugins that add one name, the one whose ID sorts last wins. The `minecraft` namespace is refused: vanilla's advancements cannot be replaced.
- An added advancement is checked when it is added. A condition that cannot be checked, an icon that is no item or does not fit a stack, a title or description that is not a plain text or translation with its style, and a name over 256 bytes are errors: a client that cannot read one of these disconnects. A parent that is not there is not: it may come from another plugin. What still hangs from nothing when the catalogue is built is left out, as vanilla does.
- A change makes a new catalogue, built on its first use. Each online player moves to it through the player file's form at the end of a tick, when the plugins that were reloaded have added theirs again, which keeps progress of advancements that are not there ([ADR 0183](0183-player-files-keep-what-they-do-not-understand.md)).
- Loot rewards are rolled with the table's random sequence and put in the inventory, or dropped when it is full.
- A function reward raises `orewyn:advancement/reward` with the player and the function's name, and every plugin that reacts to it gets it, in the next tick. A plugin checks the name.

## Consequences

The function reward is a name that any plugin can act on, and nothing happens when none does. A player who joins in the very tick of a reload, where two plugins add one name, may lose progress on criteria that only the winner has. A plugin gets no event for an advancement that rewards no function. The build after a reload reads every vanilla advancement again inside a tick, and the instance keeps their JSON in memory for it, as text: about 2.5 MB with the tags, a fifth of what JSON trees took. One plugin keeps at most 1024 advancements of at most 64 KiB each.

# ADR-0392. Plugins add advancements, and a function reward is an event

## Context

Plugins add advancements that complete from the same deeds as vanilla's. The catalogue is immutable and progress refers to it by index, yet plugins load, reload and go while players are online.

## Decision

- The host raises `orewyn:advancement/load` beside `orewyn:loot/load`, in the first tick and after each reload. A plugin adds with `host:advancements/tree` (permission `host:advancements/write`), in the JSON of a data pack ([ADR-0246](ADR-0246-plugins-edit-loot-tables-through-keyed-edits.md)).
- The host keeps the advancements of each plugin apart. Of two plugins that add one name, the one whose ID sorts last wins. The `minecraft` namespace is refused: vanilla's advancements cannot be replaced.
- An added advancement is checked when added, because a client that cannot read it disconnects. A condition that cannot be checked, an icon that is no item or does not fit a stack, a title or description that is not a plain text or translation with its style, and a name over 256 bytes are errors. A missing parent is not, as it may come from another plugin; what still hangs from nothing when the catalogue is built is left out, as in vanilla.
- A change makes a new catalogue, built on its first use. Each online player moves to it through the player file's form at the end of a tick, which keeps progress of advancements that are not there ([ADR-0135](ADR-0135-player-files-keep-what-they-do-not-understand.md)).
- Loot rewards are rolled with the table's random sequence and put in the inventory, or dropped when it is full.
- A function reward raises `orewyn:advancement/reward` with the player and the function's name in the next tick. Every plugin that reacts to it gets it, and checks the name.
- One plugin keeps at most 1024 advancements of at most 64 KiB each.

## Consequences

- Nothing happens when no plugin acts on a function name. A plugin gets no event for an advancement that rewards no function.
- A player who joins in the tick of a reload, where two plugins add one name, may lose progress on criteria that only the winner has.
- The build after a reload reads every vanilla advancement again inside a tick.

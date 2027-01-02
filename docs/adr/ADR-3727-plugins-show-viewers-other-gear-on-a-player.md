# ADR-3727. Plugins show viewers other gear on a player

## Context

Team armour, disguises and hidden loadouts need viewers to see other items on a player than it has. `equip` of `host:entities/any` changes the real items, and with them the armour value and the player's own inventory.

## Decision

- A plugin dresses a player for viewers through `host:display/write`: `show-player-gear`, `clear-player-gear`, `show-player-gear-for-all` and `clear-player-gear-for-all`. The items are packed item entries for slots 0 to 5; an entry without an item shows the slot empty.
- The kernel keeps one set of rules for each slot, as it keeps what is hidden ([ADR-0363](ADR-0363-plugins-hide-entities-from-viewers.md)): by viewer and player, per plugin, a call for everyone replacing what was said for single viewers. Among plugins the last call for a slot wins.
- The tracking pass takes a covered slot out of what a viewer is told of the player, and tells the viewer the shown item when it comes into view or the rule changes, and the real item when the rule ends. The edge knows nothing of it.

## Consequences

A viewer's client never gets the real item of a covered slot. The player's inventory, armour value and own view are unchanged, and so is all that the instance computes, such as whether it glides. A rule is not saved. A plugin dresses at most 4096 players; more are refused with a warning in the log.

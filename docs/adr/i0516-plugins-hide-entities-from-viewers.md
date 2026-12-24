# i0516. Plugins hide entities from chosen viewers

Status: accepted

## Context

Vanish, spectator modes, personal NPCs and hide and seek need a player, an NPC or an entity to be gone for some viewers and not for others. The tracker already decides who sees whom ([data model](../design/data-model.md#spatial-grid-and-tracking)), and the tab list is already worked out for each viewer ([ADR i0515](i0515-plugins-control-the-tab-list.md)).

## Decision

A plugin hides a player through `host:display/write` (`hide-player`, `show-player`, `hide-player-from-all`, `show-player-to-all`), and its own NPCs and entities through `host:npcs/write` and `host:entities/write` (`hide`, `show`, `hide-from-all`, `show-to-all`). No new contract or permission: each contract already decides what a client sees of that thing.

For each thing, a plugin says what every viewer sees and which viewers differ. A call for everyone replaces what it said for single viewers. A viewer sees the least that any plugin allows, so one plugin cannot reveal what another hides.

The kernel keeps viewers and players by UUID, and NPCs and entities by the plugin's world and number. A reconnect of the viewer or the player therefore reveals nothing, and nor does a new NPC or entity under a hidden number. A rule lasts until the plugin shows the thing again or stops; it is not saved. Rules about NPCs and entities also end when their world unloads.

The tracker treats a hidden entity as out of view, so the client gets its removal and, later, a fresh spawn with its equipment. The locator bar leaves the player out, sounds that follow the entity are not sent, and nor are the sounds and break effects of what a hidden player does with blocks, or the flight of an item into it. A spectator cannot go to or view through what it does not see. A player keeps its tab entry unless the plugin asks to unlist it.

A sound at a place, such as that of a thrown snowball, is still heard, as are chat, join and death messages. `/list`, `waypoint list` and the command suggestions leave out, for each viewer, the players that are unlisted for it, not those that are only hidden, which keep their tab entry. They read the rules themselves, so that a player who joined after the last tracking pass is not named. The console and RCON are told of everyone. There is no `can-see` read: a plugin knows what it hid.

The server list ping and Query name nobody in particular, so they leave out, and do not count, a player that a plugin unlisted from everyone, even if single viewers are shown it. The edge answers both without a tick, so the kernel tells the player's edge when that changes (`PlayerCommand::Vanished`, link version 3). One who joins again while unlisted is named until the tick of the join has run. A proxy of an older link version is not told and still names it.

## Consequences

A vanished admin needs one call. A personal NPC is hidden from all and shown to its owner. A plugin hides at most 4096 things; more are refused with a warning in the log, because the kernel applies the call after it has returned.

# ADR-0383. Plugins outline entities for chosen viewers

## Context

Team mates, targets and hidden seekers are shown by a glowing outline in a colour that only some players see. The client takes the colour from the entity's team and has each name in one team, so plugins that set teams would break each other.

## Decision

- A plugin outlines a player through `host:display/write` (`outline-player`, `clear-player-outline`, `outline-player-for-all`, `clear-player-outline-for-all`), and its own NPCs and entities through `host:npcs/write` and `host:entities/write` (`outline`, `clear-outline`, `outline-for-all`, `clear-outline-for-all`). The colour is one of the 16 chat colours.
- The kernel keeps the rules as it keeps what is hidden ([ADR-0363](ADR-0363-plugins-hide-entities-from-viewers.md)): by viewer and subject, per plugin, a call for everyone replacing what was said for single viewers. Among plugins the last call wins. Each tick it tells a viewer's edge only what began, changed or ended (`PlayerCommand::Outline`). A viewer is told nothing of what is hidden from it.
- The edge puts the glow bit on top of the entity's own flags. For the colour it moves the name into a team of its own, with the prefix and suffix of the plugin team that had it, and gives that team back when the outline ends. Plugin team calls in between keep the outline.

## Consequences

The colour also shows where the client colours names. A client has one colour for each name, so an NPC and a player with the same name share the colour of one of them. A player is not outlined for itself. A plugin has rules about at most 4096 things; more are refused with a warning in the log.

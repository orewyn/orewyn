# i0544. Plugins outline entities for chosen viewers

Status: accepted

## Context

Team mates, a target, a quest NPC and hidden seekers are shown by a glowing outline that only some players see, in a colour. The glow is a bit of the entity's shared flags. The client takes its colour from the team of the entity, and has each name in one team, so two plugins that both set teams break each other.

## Decision

A plugin outlines a player through `host:display/write` (`outline-player`, `clear-player-outline`, `outline-player-for-all`, `clear-player-outline-for-all`), and its own NPCs and entities through `host:npcs/write` and `host:entities/write` (`outline`, `clear-outline`, `outline-for-all`, `clear-outline-for-all`). The colour is one of the 16 chat colours.

The kernel keeps the rules as it keeps what is [hidden](i0516-plugins-hide-entities-from-viewers.md), in one structure: by viewer and subject UUID or number, per plugin, with a call for everyone replacing what was said for single viewers. Among plugins the last call wins. Each tick it resolves them and tells a viewer's edge only what began, changed or ended (`PlayerCommand::Outline`, link version 4). A viewer is told nothing of what is hidden from it.

The edge puts the glow bit on top of the entity's own flags, so the entity's glowing effect and stance stay. For the colour it moves the name into a team of its own, with the prefix and suffix of the plugin team that had it, and gives that team back when the outline ends. Plugin team calls in between keep the outline.

## Consequences

The colour of an outlined name also shows where the client colours names: above the head, in the tab list and in chat of that client. A vanilla client has one colour for each name, so an NPC and a player with the same name share the colour of one of them. A proxy of an older link version shows no outline. A player is not outlined for itself. A plugin has rules about at most 4096 things; more are refused with a warning in the log.

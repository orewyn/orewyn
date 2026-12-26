# ADR-0206. Player NPCs through `host:npcs`

## Context

Plugins want characters that stand in a world, and have no packets to make them with ([ADR-0005](ADR-0005-one-protocol-variant-behind-the-edge.md)).

## Decision

- A plugin spawns and removes an NPC (name, place, yaw and pitch, skin, skin layers, sneaking) with `ctx.spawn_npc(world, number, &npc)` and `ctx.remove_npc(world, number)`, over the host contract `host:npcs/write` with the permission of the same name.
- A plugin names an NPC by a world and a number. Spawning a number that exists changes that NPC, so a plugin that spawns again after a reload or a trap doubles nothing.
- The kernel owns the NPCs and their visibility: a player sees those of its world within the view distance, spectators too. A change of name, skin or skin layers takes the entity away and spawns it again; a move or a turn is a move.
- On the wire an NPC is a player entity with a profile that is not listed in the tab list. Its UUID is version 2, which no player has, made from the plugin, world and number, so it is the same on every instance and in every replay.
- An NPC is not stored. It goes when the plugin removes it, its world unloads, or its plugin is disabled or removed by a reload.
- A skin is the signed `textures` property that the plugin gives. The instance fetches nothing. A client shows a skin only with Mojang's signature, and loads textures only from Mojang's hosts.
- Limits: a name of 16 characters, a skin value of 8 KiB and a signature of 1 KiB, checked in the host before the NPC is queued, and 256 NPCs for each plugin. Nothing secret or about a player is logged.

## Consequences

Players do not collide with NPCs on the instance, and a click on one reaches no plugin.

# 0485. Player NPCs through `host:npcs` and `orewyn::kit::npc`

Status: accepted

## Context

Plugins want characters that stand in a world: a greeter in a lobby, a shop keeper. On other platforms a library (Citizens, FancyNpcs) makes them by sending player packets. An orewyn plugin has no packets ([ADR 0006](0006-one-protocol-variant-behind-the-edge.md)), and the kit computes and never calls the host ([ADR 0113](0113-the-orewyn-kit-crate.md)). Entity tracking belongs to the entities milestone.

## Decision

- The NPC is data in the kit: `orewyn::kit::npc::Npc` (name, place, yaw and pitch, skin, skin layers, sneaking), with `looking_at`. The SDK spawns it: `ctx.spawn_npc(world, number, &npc)` and `ctx.remove_npc(world, number)`, over the host contract `host:npcs/write` with the permission of the same name.
- A plugin names an NPC by a world and a number. Spawning a number that exists changes that NPC, so a plugin that starts again after a reload or a trap spawns its NPCs again and nothing doubles. Copies of one plugin in one world, such as region copies, share the numbers.
- The kernel owns the NPCs and their visibility: a player sees those of its world within the view distance, spectators too. A change of name, skin or skin layers takes the entity away and spawns it again; a move or a turn is a move.
- On the wire an NPC is a player entity with a profile that is not listed in the tab list. Its UUID is version 2, which no player has, made from the plugin, world and number, so it is the same on every instance and in every replay.
- An NPC is not stored. It goes when the plugin removes it, its world unloads, or its plugin is disabled or removed by a reload.
- A skin is the signed `textures` property that the plugin gives. The instance fetches nothing. A client shows a skin only with Mojang's signature, and loads textures only from Mojang's hosts.
- `ponytail:` every viewer checks every NPC of its world each tick, players do not collide with NPCs on the instance, and a click on one reaches no plugin. Upgrade path: the entity tracking of the entities milestone, and an event for a click.

## Security

1. Largest input: a name of 16 characters, a skin value of 8 KiB and a signature of 1 KiB, checked in the host before the NPC is queued; 256 NPCs for each plugin.
2. A plugin pays for its own NPCs; each client is sent at most 256 per plugin that the admin permitted.
3. Nothing waits for another side.
4. No panic path: the values are checked in `host_npcs`, with a test.
5. The permission is not granted unless the admin approves it, as every permission.
6. Nothing secret or about a player is logged.

## Consequences

Lobbies can have characters without entity support. Because an NPC cannot be clicked yet, it cannot open a menu; that needs the click event.

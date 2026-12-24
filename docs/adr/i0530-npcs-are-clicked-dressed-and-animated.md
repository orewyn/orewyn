# i0530. NPCs are clicked, dressed and animated

Status: accepted

## Context

A plugin could put a player NPC in a world ([ADR 0485](0485-player-npcs.md)) but not hear a click on it, give it items or make it move. The `Npc` type that describes one lives in `orewyn/satchel`, and a spawn of a number that is there replaces it.

## Decision

- A hit or a use of an NPC is a client event of its own, `orewyn:player/npc-click` ([ADR 0132](0132-client-events.md)), with the plugin ID, the NPC's number, the hand and whether it was a hit. It is not `orewyn:player/attack`: nothing is there to hurt, so there is nothing to cancel. The instance drops a click on an NPC more than 8 blocks away or from a spectator.
- Equipment, name tag, viewer skin, animations and turns are separate calls of `host:npcs/write`, not new fields of the spawn. The first three are kept when the number is spawned again.
- A name tag is hidden by a team on the viewer's client, as an outline colour is ([ADR i0544](i0544-plugins-outline-entities-for-viewers.md)). A client has one team for each name, so one team holds both.
- The viewer's skin is put into the profile by the viewer's own connection, from the signed `textures` of its profile.
- A turn for one viewer is sent once and not remembered.
- Of the animations and turns of one tick, the last of each kind for an NPC (and viewer) is sent, so a plugin cannot flood a client.

## Consequences

`orewyn/satchel` needs no change. Changing the name tag or the viewer skin spawns the NPC again for those who see it, under a new entity ID. A plugin that wants an NPC to keep looking at a viewer turns it again when it moves or comes back into view; `orewyn/satchel#39` builds on that.

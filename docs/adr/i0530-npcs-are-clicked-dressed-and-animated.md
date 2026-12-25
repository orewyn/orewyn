# i0530. NPCs are clicked, dressed and animated

Status: accepted

## Context

A plugin could put a player NPC in a world ([ADR 0485](0485-player-npcs.md)) but not give it items or make it move. Hits and uses of NPCs are already `orewyn:player/attack` and `interact-entity` ([ADR i0959](i0959-hit-and-use-events-name-any-entity.md)). The `Npc` type that describes one lives in `orewyn/satchel`, and a spawn of a number that is there replaces it.

## Decision

- A click on an NPC is no event of its own: the events of ADR i0959 name it by plugin and number.
- Equipment, name tag, viewer skin, animations and turns are separate calls of `host:npcs/write`, not new fields of the spawn. The first three are kept when the number is spawned again.
- A name tag is hidden by a team on the viewer's client, as an outline colour is ([ADR i0544](i0544-plugins-outline-entities-for-viewers.md)). A client has one team for each name, so one team holds both.
- The viewer's skin is put into the profile by the viewer's own connection, from the signed `textures` of its profile.
- A turn for one viewer is sent once and not remembered.
- Of the animations and turns of one tick, the last of each kind for an NPC (and viewer) is sent, so a plugin cannot flood a client.

## Consequences

`orewyn/satchel` needs no change. Changing the name tag or the viewer skin spawns the NPC again for those who see it, under a new entity ID. A plugin that wants an NPC to keep looking at a viewer turns it again when it moves or comes back into view; `orewyn/satchel#39` builds on that.

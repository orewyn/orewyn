# ADR-0376. NPCs are clicked, dressed and animated

## Context

Player NPCs ([ADR-0206](ADR-0206-player-npcs.md)) need items, name tags, skins, animations and turns.

## Decision

- A click on an NPC is no event of its own: the hit and use events name it by plugin and number ([ADR-0435](ADR-0435-hit-and-use-events-name-any-entity.md)).
- Equipment, name tag, viewer skin, animations and turns are separate calls of `host:npcs/write`, not fields of the spawn. The first three are kept when the number is spawned again.
- A name tag is hidden by a team on the viewer's client, as an outline colour is ([ADR-0383](ADR-0383-plugins-outline-entities-for-viewers.md)). A client has one team for each name, so one team holds both.
- The viewer's skin is put into the profile by the viewer's own connection, from the signed `textures` of its profile.
- A turn for one viewer is sent once and not remembered.
- Of the animations and turns of one tick, the last of each kind for an NPC (and viewer) is sent, so a plugin cannot flood a client.

## Consequences

Changing the name tag or the viewer skin spawns the NPC again for those who see it, under a new entity ID. A plugin that wants an NPC to keep looking at a viewer turns it again when the viewer moves or comes back into view.

# i1036. Entities are saved with their chunk

Status: accepted. It adds the saving that [ADR i0194](i0194-plugin-entities.md) and [ADR 0665](0665-tracking-in-the-tick.md) left out.

## Context

The entities of the kernel store (mobs, loose items and orbs, entities of plugins and commands) were never saved. They must be there after their chunk or the instance loads again ([issue 1036](https://github.com/orewyn/orewyn/issues/1036)), and vanilla must still open the world.

## Decision

- They stay entities of the store. A chunk holds them as `Chunk::entities` only as they were loaded or as they are about to be saved. Before the chunks of a world are saved or leave memory, and before an export or a template, the kernel writes its entities into them; a chunk whose list differs is changed, and so is saved. When a chunk leaves memory, its entities leave the world.
- They are written to `entities/` in vanilla's form: type, UUID, position, motion, rotation, `OnGround`, `PersistenceRequired`, the `Age` and `InLove` of an animal, the stack or value of a loose entity and the riders. What orewyn keeps besides is in one `orewyn` compound, which vanilla ignores: the plugin, its number, components and stored values, what the spawn cycle keeps, and the synchronised data of an entity. Every other key of a loaded entity is written back.
- An entity that another program wrote is run when it is a mob, a dropped item or an experience orb. Without `PersistenceRequired` a mob despawns as vanilla's does. Every other one is kept in its chunk and written back.
- An entity of a plugin that is not running, or whose components have another version now, is kept in its chunk and not run, so that no data is lost. One whose number a live entity has taken is dropped.
- A stored UUID that a live entity has is replaced, as in a second copy of one template.

Rejected: entities as chunk data, as the placed ones are ([ADR i0190](i0190-placed-entities-live-in-their-chunk.md)). They move every tick, and the store gives them components, events and queries.

## Consequences

Known limits, each a shortcut:

- ~~An entity in a chunk that is not loaded is not saved.~~ Its chunk loads for it ([ADR i1125](i1125-entities-load-the-chunk-they-are-in.md)).
- Firework rockets and lightning are not saved. Arrows, tridents and thrown things are, since [ADR i1124](i1124-shots-are-saved-with-their-chunk.md).
- A loaded vanilla mob shows its colour, variant and name ([ADR i1123](i1123-loaded-mobs-show-their-looks.md)). Who fed an animal in love is not saved.
- Display and interaction entities that another program wrote are shown ([ADR i1126](i1126-loaded-displays-are-shown.md)).
- A plugin reads nothing of an entity whose chunk is not loaded, and may give its number to another, which then replaces it.
- A chunk with entities is written again at each save.
- A temporary world whose chunks are never saved keeps a chunk with entities in memory once they were written into it.

The security questions ([standards](../design/security.md)): the new input is the entity file of a world that the instance loads. It is read by the lossless decoder of [ADR 0221](0221-entity-and-poi-files-and-the-coverage-table.md), within the size limits of the region files. A position must be finite and in its chunk, a component row must have its declared size and version, a stack is read by the item table, and a plugin's entities count towards its 1024. The synchronised data of the `orewyn` compound is trusted as the rest of the world folder is. There is no new listener, packet, host import, queue or config key.

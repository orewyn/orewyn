# ADR-0448. Entities are saved with their chunk

## Context

Mobs, loose items, orbs and the entities of plugins and commands must be there after their chunk or the instance loads again, and vanilla must still open the world. They move every tick and need components, events and queries, so they are not chunk data as placed entities are.

## Decision

- They stay entities of the store. A chunk holds them as `Chunk::entities` only as loaded or about to be saved. Before the chunks of a world are saved or leave memory, and before an export or template, the kernel writes its entities into them; a chunk whose list differs is changed. When a chunk leaves memory, its entities leave the world.
- They are written to `entities/` in vanilla's form: type, UUID, position, motion, rotation, `OnGround`, `PersistenceRequired`, the `Age` and `InLove` of an animal, the stack or value of a loose entity and the riders. What orewyn keeps besides is in one `orewyn` compound, which vanilla ignores: plugin, number, components and stored values, what the spawn cycle keeps, and the synchronised data. Every other key of a loaded entity is written back.
- An entity that another program wrote is run when it is a mob, dropped item or experience orb. Without `PersistenceRequired` a mob despawns as vanilla's does. Every other one is kept in its chunk and written back.
- An entity of a plugin that is not running, or whose components have another version, is kept in its chunk and not run. One whose number a live entity has taken is dropped.
- A stored UUID that a live entity has is replaced.
- An entity whose chunk is not loaded pins it ([ADR-0465](ADR-0465-entities-load-the-chunk-they-are-in.md)).
- The entity file is untrusted input, read by the lossless decoder ([ADR-0167](ADR-0167-entity-and-poi-files-and-the-coverage-table.md)) within the size limits of region files. A position must be finite and in its chunk, a component row must have its declared size and version, a stack is read by the item table, and a plugin's entities count towards its limit. The synchronised data of the `orewyn` compound is trusted as the rest of the world folder is.

## Consequences

- Firework rockets and lightning are not saved.
- Who fed an animal in love is not saved.
- A plugin reads nothing of an entity whose chunk is not loaded, and may give its number to another, which then replaces it.
- A chunk with entities is written again at each save.
- A temporary world whose chunks are never saved keeps a chunk in memory once entities were written into it.

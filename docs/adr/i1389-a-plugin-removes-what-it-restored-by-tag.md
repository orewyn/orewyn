# i1389. A plugin removes what it restored by a tag

Status: accepted

## Context

A plugin places saved entities with `restore` ([ADR i0660](i0660-schematics-hold-entities.md)) and learns nothing about them, so an undone paste leaves them behind. They are placed at the end of the tick, over several ticks for a large list, and are of three kinds that the kernel keeps apart: mobs and other running entities, placed entities (stands, frames, paintings), and carts and boats.

## Decision

- `restore-tagged` is `restore` with a tag that the plugin chooses. The host notes `<tag> <plugin>` on each entity and rider under the NBT key `orewyn:restored`, which storage writes back as it was.
- `remove-restored` removes the entities of a world that carry the note of the calling plugin and the tag, at the end of the tick, without drops.
- The key is taken off the data a plugin passes, as the server's other keys are.

Numbered plugin entities were not used: those go when their plugin is disabled, and a paste must stay. Returning UUIDs was not used: the call returns before the entities exist, and the plugin would have to store 16 bytes for each.

## Consequences

An undo stores one number for each paste, and it works after a restart. Removing looks at every entity of the loaded chunks of the world. Entities in chunks that are not loaded stay. A structure block that saves a marked entity copies the mark.

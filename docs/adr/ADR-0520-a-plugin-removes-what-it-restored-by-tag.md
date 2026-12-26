# ADR-0520. A plugin removes what it restored by a tag

## Context

`restore` ([ADR-0403](ADR-0403-schematics-hold-entities.md)) places entities at the end of the tick and tells the plugin nothing about them. Numbered plugin entities go when the plugin is disabled, and returned UUIDs do not exist yet when the call returns.

## Decision

- `restore-tagged` is `restore` with a tag that the plugin chooses. The host notes `<tag> <plugin>` on each entity and rider under the NBT key `orewyn:restored`, which storage writes back as it was.
- `remove-restored` removes, at the end of the tick and without drops, the entities of a world that carry the note of the calling plugin and the tag.
- The key is taken off the data that a plugin passes.

## Consequences

The note works after a restart. Entities in chunks that are not loaded stay. A structure block that saves a marked entity copies the mark.

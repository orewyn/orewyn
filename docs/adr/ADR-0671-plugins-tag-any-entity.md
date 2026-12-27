# ADR-0671. Plugins tag any entity

## Context

A plugin that provides `tag` has to write and list the tags that the `tag=` selector reads, on players and on entities that are not its own.

## Decision

- `host:entities/any` of [ADR-0642](ADR-0642-plugins-act-on-any-entity.md) adds and removes a tag by UUID, under the same permission, at the end of the tick.
- It lists the tags by UUID from the published view ([ADR-0578](ADR-0578-plugins-read-a-published-view.md)), where the kernel writes only the tags that changed.
- A plugin adds one word of at most 1024 bytes, as the `tag` command does, so that `tag=` can name it.
- The list is bytes, each tag behind its length, because a saved tag may hold any character and a contract has no list of strings.

## Consequences

- A tag shows in the list from the tick after it was added.
- Adding does not say whether the tag was new or whether the entity already had 1024. A plugin that needs to know lists the tags.
- NPCs, placed entities, carts, boats and falling blocks have no tags.

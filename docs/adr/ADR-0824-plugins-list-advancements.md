# ADR-0824. Plugins list the advancements

## Context

A plugin grants and revokes advancements by ID ([ADR-0392](ADR-0392-plugins-add-advancements.md)), but cannot see which there are or how they hang together, so it cannot act on a whole tree or a branch of one.

## Decision

- A host contract `host:advancements/read` with `all`: every advancement of the instance, vanilla's and those of plugins, in the order of their IDs, each with its parent and the names of its criteria.
- It has a permission of its own, `host:advancements/read`: a plugin that only reads does not get to add. Decide may call it.
- It answers the whole list and no part of the tree. Walking it is the plugin's.

## Consequences

- A call copies the whole list, so a plugin asks when it needs it and not each tick.
- It gives no requirement groups, rewards or display.

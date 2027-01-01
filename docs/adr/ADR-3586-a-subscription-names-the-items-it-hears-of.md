# ADR-3586. A subscription names the items that it hears of

## Context

A conflict is found at load from the fields that each plugin declares, so a plugin that takes the debug stick and one that takes the honeycomb both set `cost` of `orewyn:player/use-item-on-block` and could not be in one band.

## Decision

A subscription to `orewyn:player/use-item-on-block` can name `items`, a list of item IDs. The plugin hears of the event only for those, to decide and to react, and two subscriptions with no item in common are no conflict.

## Consequences

A use of an item that no subscription hears of is not held back a tick. The lists are of items alone, so two plugins that take one item on different blocks, such as an axe on copper and on logs, still meet. A tag is not accepted, because the conflicts are found from the manifests, without the data packs.

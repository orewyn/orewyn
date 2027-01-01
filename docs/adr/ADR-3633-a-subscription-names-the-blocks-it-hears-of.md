# ADR-3633. A subscription names the blocks that it hears of

## Context

[ADR-3586](ADR-3586-a-subscription-names-the-items-it-hears-of.md) compares the items alone, so a plugin that takes an axe on copper and one that takes an axe on logs could not be in one band.

## Decision

A subscription to `orewyn:player/use-item-on-block` can name `blocks`, a list of block IDs, beside `items`. The plugin hears of the event only for a use of one of its items on one of its blocks. Two subscriptions are no conflict when they share no item or share no block.

## Consequences

Each plugin has one list of items and one of blocks, not pairs, so a plugin that takes two items on two blocks claims all four uses. A tag is still not accepted, because the conflicts are found from the manifests.

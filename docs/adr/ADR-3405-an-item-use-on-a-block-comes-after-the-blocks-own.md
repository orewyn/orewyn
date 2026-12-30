# ADR-3405. An item's use on a block comes after the block's own

## Context

`orewyn:player/use-on-block` is raised before the kernel does anything, so a plugin that decides what an item does to a block, such as the debug stick, could only cancel the whole click. A lever, a door or a chest was then not used, which vanilla does first.

## Decision

The kernel raises `orewyn:player/use-item-on-block` when the block's own use took nothing, or a sneak skipped it, and holds the item's use back until it is decided ([ADR-0358](ADR-0358-break-and-place-events-hold-the-act-back.md)). A cancel stops the use. The field `cost` takes it: the core does nothing with the item, pays the `ItemCost` of [ADR-3421](ADR-3421-a-claimed-use-answers-with-its-cost.md), counts the item as used and raises `item_used_on_block`.

## Consequences

While a plugin watches the event, each use of an item on a block happens one tick later. A use-item that the client sends in the same tick is not held back by it. Only the main hand raises it, as only that hand places.

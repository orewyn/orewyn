# ADR-1620. Plugins claim the loot of containers

## Context

A plugin that gives structure chests their loot replaces `vanilla:loot`, so it must hear of every use that needs the contents of a container, within the tick, and fill it as vanilla does ([ADR-0346](ADR-0346-a-container-rolls-its-loot-when-it-is-opened.md)).

## Decision

- `loot` is a hook of `[plugin.blocks]`, asked through `orewyn:block/station` as the questions of stations are. A claim names a container block, or the type of a cart or chest boat.
- The plugin answers the table, seed and luck. The core rolls, spreads the stacks over the free slots and gives the advancement trigger, so the plugin writes no items.
- `host:loot/tables.fill` and `fill-entity` fill a container at the end of the tick, for a plugin that decides when.
- A claim is asked about also when `vanilla:loot` is off.

## Consequences

A call of a plugin cannot ask another one. When it reads an unfilled claimed container, the claimant is asked right after the call, and the reader gets the loot at its next read. `level.destroy` of such a container does not ask. A roll finds no structures, so a treasure map stays blank.

# ADR-0665. The smelt hook runs campfires

## Context

A campfire takes recipes as a furnace does, but has no screen and no input slot: a player puts one item on it, and the item drops when it is done. [ADR-0563](ADR-0563-plugins-run-station-blocks.md) gives plugins furnaces, stands and enchanting tables.

## Decision

- A plugin claims `minecraft:campfire` and `minecraft:soul_campfire` with the hook `smelt`. It gets no function of its own.
- The core asks when a player puts an item on the fire: `none` refuses it, `time` is how long it cooks. It asks again when the item is done, and drops `becomes`. It keeps no answer between the two, so the block entity is that of vanilla.
- `none` at the end drops the item as it was, as vanilla does for an item without a recipe.
- `experience` counts for nothing, as a campfire gives none.
- A call that fails when an item is put on takes nothing. One that fails at the end leaves the item on the fire, and is made again after 100 ticks.

## Consequences

- The plugin must answer for an item at the end as it did at the start, or the item drops as something else.
- The client knows only the recipes of the instance. For an item that only the plugin takes, it can show the placing of a block for a moment.

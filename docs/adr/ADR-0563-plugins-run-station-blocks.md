# ADR-0563. Plugins run station blocks by answering what they make

## Context

The work of furnaces, brewing stands and enchanting tables leaves the core, while screens, slots, clicks, hoppers and saved block entities stay. The block hooks of [ADR-0561](ADR-0561-plugins-give-blocks-their-behaviour.md) cannot write the progress arrow or the slot rules.

## Decision

- A plugin claims a station with the hooks `smelt`, `brew` and `enchant`, with the rules of the other claims: one plugin for each pair, the permission `host:blocks/behaviour`, one instance.
- The core runs the station. It asks the plugin only what the input becomes, in how many ticks, and what it costs, through `orewyn:block/station`, an interface separate from `orewyn:block/behaviour`.
- A claimed block uses no vanilla recipe or offer, also with `vanilla:crafting` on. Fuel values are the items' own.
- A furnace and a stand keep the answer until their items differ; a failed call is made again after 100 ticks. A table asks each time, so a plugin must answer the same for the same item and seed.
- A furnace names what it cooked `orewyn:experience/<thousandths>` in `RecipesUsed`, so the experience survives a restart and a change of plugin. Vanilla ignores the unknown recipe.
- A claimed stand accepts any item as ingredient or bottle, since the core has no list of what the plugin takes.

## Consequences

- A station cannot react to the world without a change of its items, and the plugin cannot choose the fuel.
- An offer that costs less than the client's own minimum (button number in lapis and `needs` in levels) cannot be pressed below it.

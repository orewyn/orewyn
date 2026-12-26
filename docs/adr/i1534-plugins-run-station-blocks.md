# i1534. Plugins run station blocks by answering what they make

Status: accepted

## Context

The work of furnaces, brewing stands and enchanting tables leaves the core ([core](../design/core.md), [issue 1534](https://github.com/orewyn/orewyn/issues/1534)). Screens, slots, clicks, hoppers and saved block entities stay. A plugin cannot run a furnace through the block hooks of [ADR i1532](i1532-plugins-give-blocks-their-behaviour.md): it cannot write the progress arrow or the slot rules, and `host:recipes` cannot decide for one block, brew or price an enchantment.

## Decision

- A plugin claims a station with the hooks `smelt`, `brew` and `enchant`, with the rules of the other claims: one plugin for each pair, the permission `host:blocks/behaviour`, one instance.
- The core keeps running the station. It asks the plugin only what the input becomes, in how many ticks, and what it costs (`orewyn:block/station`). It is a separate interface from `orewyn:block/behaviour`, so plugins that claim no station load unchanged.
- A claimed block uses no vanilla recipe or offer, also with `vanilla:crafting` on. Fuel values stay items' own.
- A furnace and a stand keep the answer until their items differ; a failed call is made again after 100 ticks. A table asks each time, so a plugin must answer the same for the same item and seed.
- A furnace names what it cooked `orewyn:experience/<thousandths>` in `RecipesUsed`, so the experience survives a restart and a change of plugin. Vanilla ignores the unknown recipe.
- A claimed stand accepts any item as ingredient or bottle, since the core has no list of what the plugin takes.

## Consequences

- A plugin makes a station of its own with three functions and no tick of its own.
- A station cannot react to the world without a change of its items, and the plugin cannot choose the fuel.
- An offer that costs less than the client's own minimum (button number in lapis and `needs` in levels) still cannot be pressed below it.

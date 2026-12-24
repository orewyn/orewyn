# i0250. Brewing stands follow the furnace

Status: accepted

## Context

[Issue 250](https://github.com/orewyn/orewyn/issues/250) asks for brewing stands. This Minecraft version ships the brewing recipes as data (`recipe/brewing`), and the fuel as the `brewing_fuel` component of an item, whose values are context providers that `extract-data` does not write out.

## Decision

- The recipes are read from the data by the recipe loader, so a new version brings its own. The number of brews of each provider is a table beside that of the furnace fuels.
- A stand with something to do is kept in the kernel and ticked, as a furnace is ([`kernel::inventory::brewing`](../../crates/orewyn/src/kernel/inventory/brewing.rs)). `State::put_contents` is the one place that takes up new contents of either.
- The timers of a screen are one value, a furnace's or a stand's.
- A screen slot's rule asks the recipes what a bottle slot and the ingredient slot take, so no list of items is copied.

## Consequences

- Plugins cannot add or remove brewing recipes.
- Taking a brewed potion out does not yet grant the `brewed_potion` advancements ([issue 261](https://github.com/orewyn/orewyn/issues/261)).
- `ponytail:` every fuel brews at speed 1, which is all that vanilla has.

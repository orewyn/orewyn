# ADR-0284. Brewing stands follow the furnace

## Context

The brewing recipes are data (`recipe/brewing`), and the fuel is the `brewing_fuel` component of an item, whose values are context providers that `extract-data` does not write out.

## Decision

- The recipe loader reads the recipes from the data, so a new version brings its own. The number of brews of each provider is a table beside that of the furnace fuels.
- A stand with something to do is kept in the kernel and ticked, as a furnace is. `State::put_contents` is the one place that takes up new contents of either.
- The timers of a screen are one value, a furnace's or a stand's.
- A screen slot's rule asks the recipes what a bottle slot and the ingredient slot take, so no list of items is copied.

## Consequences

Plugins cannot add or remove brewing recipes. Every fuel brews at speed 1, which is all that vanilla has.

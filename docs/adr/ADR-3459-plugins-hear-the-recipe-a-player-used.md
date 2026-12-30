# ADR-3459. Plugins hear which recipe a player used

## Context

A plugin that unlocks recipes ([#3459](https://github.com/orewyn/orewyn/issues/3459)) must know which recipe made what a player took. `orewyn:player/crafted` names only the item, and several recipes make one item.

## Decision

- `orewyn:player/used-recipe` tells the player and the name of the recipe, as one of the facts of [ADR-1619](ADR-1619-plugins-hear-what-a-player-did.md).
- A take from a crafting grid raises it for the recipe that matched. A take from a furnace raises it once for each recipe that the furnace counted.
- Only a recipe that the recipe book can show is told, as only those can be unlocked. It is told also with `vanilla:recipe-book` off.

## Consequences

A furnace that a plugin runs counts no names, so a take from it raises nothing.

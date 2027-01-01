# ADR-3474. A plugin turns on the cooking recipes, and a claimed furnace counts them

## Context

A furnace that a plugin runs counted no recipe names, so a take unlocked nothing and raised no `orewyn:player/used-recipe` ([ADR-3459](ADR-3459-plugins-hear-the-recipe-a-player-used.md), [#3474](https://github.com/orewyn/orewyn/issues/3474)). The recipe book holds only recipes of the instance, and [ADR-0709](ADR-0709-a-plugin-turns-on-the-recipes-of-the-data.md) let no plugin turn on vanilla's cooking recipes there.

## Decision

- `turn-on-vanilla` also takes `smelting`, `blasting`, `smoking` and `campfire_cooking`. This replaces the part of ADR-0709 that refuses cooking recipes. Smithing and brewing recipes still cannot be turned on.
- When the answer of `smelt` makes the same result, for the same experience, as the instance's recipe for that input and station, the furnace counts that recipe by its name. Otherwise it keeps the experience alone, as before.

## Consequences

- The contract of `smelt` does not change. A plugin that answers with `host:recipes/read` gets the names, and so does one that reads vanilla's data itself, once the kind is on.
- A plugin that changes the result or the experience of a recipe unlocks nothing with that take. A changed cooking time does not matter.

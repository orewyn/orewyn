# ADR-0709. A plugin turns on the crafting and stonecutting recipes of the data

## Context

The recipe matcher is the core's and the vanilla recipes are a plugin's ([ADR-0554](ADR-0554-orewyn-is-only-the-core.md)). With `vanilla:crafting` off, a plugin cannot provide them with `add` ([ADR-0344](ADR-0344-plugins-edit-recipes.md)): there are more than its limit of edits, it refuses the types that read components ([ADR-0217](ADR-0217-recipes-that-read-components.md)), and a recipe that one plugin adds cannot be removed by another.

## Decision

- `host:recipes/edit` gets a function that turns on the vanilla recipes of one kind, which the instance reads from its extracted data. It has the permission of the other edits, `host:recipes/write`.
- The kinds are `crafting`, which is every type of the crafting grid with those that read components, and `stonecutting`. Any other kind is refused.
- The recipes stay vanilla's. A removal by any plugin hides them, a recipe that is added under the same ID replaces them, and the recipes of plugins are tried and listed in the order of ADR-0344.
- The call is an edit like the others: it applies after the plugins of the tick, doing it again changes nothing, and it is dropped when the plugin is reloaded, turned off or removed. A kind is on while at least one plugin has it on, or `vanilla:crafting` is on.
- The core turns no kind on by itself once `vanilla:crafting` leaves it. An instance on which no plugin asks has only the recipes that plugins add.

## Consequences

- The core keeps the code that reads and matches every recipe type of the grid, and no list of recipes. Which recipes exist is the choice of a plugin.
- A plugin turns on a whole kind and removes what it does not want.
- Cooking, smithing and brewing recipes cannot be turned on. The plugin that claims the station holds them ([ADR-0563](ADR-0563-plugins-run-station-blocks.md)).

# 0570. Recipes that read components

Status: accepted

## Context

Most recipes need only item IDs. Dyeing, repairing, copying banners and books, shields, decorated pots, firework rockets and stars, and the recipes that carry data over (`crafting_transmute`) read the components of the stacks in the grid. A stack keeps the components it does not use as NBT that the model does not read ([ADR 0245](0245-the-item-stack.md)).

## Decision

The model holds a list of `SpecialRecipe` values, each with `craft(grid, width)`, and asks them only when no plain recipe matches. The implementations live in `orewyn-storage` (`anvil::crafting`), beside the only code that reads item NBT. The kernel asks the model and never looks at NBT. A recipe type that the loader does not know is an error at startup, unless it is listed with the milestone that builds it.

Food on a campfire stays on the fire until a player takes it or breaks the block, because there are no items on the ground before the entities milestone. A cartography table copies a saved map here ([ADR i0165](i0165-scaling-and-locking-maps.md)); scaling and locking change map data and came with [ADR i0165](i0165-scaling-and-locking-maps.md). A furnace counts its finished recipes in `RecipesUsed` and keeps them in the block entity; players gain no experience until there is experience.

## Consequences

A new special recipe is one type in one place. The model stays free of NBT. A test counts every recipe type as built or listed with its milestone.

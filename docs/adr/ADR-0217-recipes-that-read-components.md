# ADR-0217. Recipes that read components

## Context

Dyeing, repairing, copying and other recipes read the components of the stacks in the grid, which the model keeps as NBT that it does not read ([ADR-0174](ADR-0174-the-item-stack.md)).

## Decision

The model holds a list of `SpecialRecipe` values, each with `craft(grid, width)`, and asks them only when no plain recipe matches. The implementations live in `orewyn::storage::anvil::crafting`, beside the only code that reads item NBT. The kernel asks the model and never looks at NBT. A recipe type that the loader does not know is an error at startup, unless it is listed as not built.

## Consequences

A new special recipe is one type in one place, and the model stays free of NBT.

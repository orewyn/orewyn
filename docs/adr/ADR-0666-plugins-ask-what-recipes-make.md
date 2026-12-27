# ADR-0666. Plugins ask what the recipes of the instance make

## Context

A plugin that claims a station replaces all recipes of the block ([ADR-0563](ADR-0563-plugins-run-station-blocks.md)). Recipes that other plugins added ([ADR-0344](ADR-0344-plugins-edit-recipes.md)) then do not work there, and the claimant cannot see them.

## Decision

- A host contract `host:recipes/read` with `cooking`: a kind (`smelting`, `blasting`, `smoking`, `campfire_cooking`) and an item give the result, the time and the experience, or `none`.
- It has a permission of its own, `host:recipes/read`: a plugin that only reads recipes does not get to change them. Decide may call it.
- It answers from the recipes of the instance: vanilla's when the instance has them, with the edits of all plugins, as a station without a claim uses them.
- The claimant decides which answers it takes, and which recipe wins. The core does not mix the recipes into a claimed block.
- It answers for one item and lists nothing, so a call costs one lookup and copies one stack.

## Consequences

- Brewing, crafting, stonecutting and smithing recipes cannot be asked for, and a brewing stand gets no recipes of other plugins: `host:recipes` cannot add brewing recipes.
- A claimed furnace keeps the answer of its plugin until its items differ, also when the recipes change.

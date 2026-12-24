# i0445. Plugins edit recipes

Status: accepted

## Context

Plugins must add recipes with their own result items and remove vanilla ones (issue 445). Loot tables already take keyed edits ([ADR 0681](0681-plugins-edit-loot-tables-through-keyed-edits.md)). Recipes were read once and never changed, and there was no smithing table.

## Decision

- As for loot: the host raises `orewyn:recipe/load` in the first tick and after each reload, and a plugin edits with `host:recipes/edit` (permission `host:recipes/write`): `add` adds or replaces a recipe by its ID, `remove` removes a vanilla one. The host keeps the edits of each plugin apart and drops them when the plugin is reloaded, turned off or removed. A removal hides only vanilla's recipe; of two plugins that add one ID, the one whose ID sorts last wins.
- A plugin's recipe is JSON in the form of vanilla's data, so the result takes `count` and `components`. The types are shaped, shapeless, smelting, blasting, smoking, campfire cooking, stonecutting and smithing transform.
- A plugin's crafting, cooking and smithing recipes are tried before vanilla's. A plugin's stonecutting recipes are listed after vanilla's.
- After the plugins of a tick, the instance reads the recipes again with all edits, swaps them in, and sends each player its recipe book again. Open stonecutters and smithing tables close, as the client numbers what it was given.
- A recipe from a plugin is untrusted: its ID and tag names are plain, because they become file paths, unknown items are refused, the JSON is at most 16 KiB, a plugin keeps at most 1024 edits, experience is at most 100 per use, and matching is polynomial.
- The smithing table screen and `smithing_transform`, vanilla's included, are built here. Armour trims stay with issue 249.

## Consequences

A removed recipe leaves the recipe book. A plugin's recipe is in the book once a player has unlocked it, which crafting it does; the book shows its result without components. The stonecutter's list shows results without components too. A mob's `furnace_smelt` loot still uses vanilla's smelting recipes. Each edit after the start reads every recipe file again.

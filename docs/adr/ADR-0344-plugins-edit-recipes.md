# ADR-0344. Plugins edit recipes through keyed edits

## Context

Plugins must add recipes with their own result items and remove vanilla ones, as they edit loot tables ([ADR-0246](ADR-0246-plugins-edit-loot-tables-through-keyed-edits.md)).

## Decision

- The host raises `orewyn:recipe/load` in the first tick and after each reload, and a plugin edits with `host:recipes/edit` (permission `host:recipes/write`): `add` adds or replaces a recipe by its ID, `remove` removes a vanilla one.
- The host keeps the edits of each plugin apart and drops them when the plugin is reloaded, turned off or removed. A removal hides only vanilla's recipe; of two plugins that add one ID, the one whose ID sorts last wins.
- A plugin's recipe is JSON in the form of vanilla's data, so the result takes `count` and `components`. The types are shaped, shapeless, smelting, blasting, smoking, campfire cooking, stonecutting and smithing transform.
- A plugin's crafting, cooking and smithing recipes are tried before vanilla's. A plugin's stonecutting recipes are listed after vanilla's.
- After the plugins of a tick, the instance reads the recipes again with all edits, swaps them in, and sends each player its recipe book again. Open stonecutters and smithing tables close, as the client numbers what it was given.
- A plugin's recipe is untrusted: its ID and tag names are plain, because they become file paths, unknown items are refused, the JSON is at most 16 KiB, a plugin keeps at most 1024 edits, experience is at most 100 per use, and matching is polynomial.

## Consequences

A removed recipe leaves the recipe book. A plugin's recipe is in the book once a player has unlocked it by crafting. The book and the stonecutter's list show results without components. A mob's `furnace_smelt` loot uses vanilla's smelting recipes. Each edit after the start reads every recipe file again.

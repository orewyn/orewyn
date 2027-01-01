# ADR-3623. A plugin answers a crafting grid that no recipe takes

## Context

A recipe that a plugin adds has a fixed result ([ADR-0344](ADR-0344-plugins-edit-recipes.md)), and the crafting events only cancel. Some results depend on the items, such as a map that is zoomed out. A player's own grid has no block, so a claim of a block cannot ask for it.

## Decision

- A manifest names items in `crafting`, which needs `host:recipes/write`. The plugin then runs once for the instance, as with a claim.
- `orewyn:block/station` gets `craft`. It gets the world, the width and one item of each filled cell with its components, and answers the result and what stays in each cell, or `none`.
- The instance asks only where no recipe takes the items and the grid holds a named item. It asks in the player's own grid, at a crafting table and in a crafter. Of several plugins that name an item of the grid, the one that loads last is asked first, and the first answer wins.
- A take uses up one item of each filled cell. Only what the answer names stays: the remainder of the item, such as a bucket, is not added.
- An answer for an empty cell, two answers for one cell, or no single result makes nothing, with a warning in the log.
- As for the other stations ([ADR-0563](ADR-0563-plugins-run-station-blocks.md)), the plugin is asked at each click and each change of the screen. An answer holds only for the grid that it was asked about, and the same items must give the same answer.

## Consequences

- A plugin cannot ask for every grid, only for those with items that it names. So a click on another grid costs no call.
- The limit of `limited_crafting` does not lock what a plugin answers, as no recipe of the recipe book stands for it.
- The answer does not depend on who crafts, as a crafter has no player.
- `host:recipes/read.crafting` answers from recipes only.

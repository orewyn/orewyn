# ADR-0268. Hunger is a kernel step, and difficulty is a world's

## Context

Hunger, food and natural healing act on a player's health each tick, and they depend on the difficulty of the world, with vanilla's numbers.

## Decision

- `orewyn::kernel::hunger` keeps the food data beside the health of each player, and ticks it after the environment. Movement, jumps, attacks, hurts and broken blocks add exhaustion where the kernel sees them. Creative and spectator players gain none.
- A food is a use of the held item: it counts its ticks while the same item stays in the same slot, then feeds and leaves its bowl, bottle or bucket. The table of foods is the one of the combat rules; a `food` component on a stack is not read.
- A potion is a drink without food points, whose effects come from the stack. Food gives and removes effects through `Food::consume`.
- Starvation goes through `strike` as `minecraft:starve`, so plugins see it in `orewyn:player/damage`.
- The difficulty of a world is `difficulty` in the config, else `difficulty_settings.difficulty` of the save's `level.dat`, else vanilla's `easy`. Worlds of one save share it, and `/difficulty` (operator level 2) writes it to the save.
- The config key `difficulty` takes four words and refuses any other.
- Food data is saved with the player under vanilla's keys, and clamped to vanilla's ranges when read.

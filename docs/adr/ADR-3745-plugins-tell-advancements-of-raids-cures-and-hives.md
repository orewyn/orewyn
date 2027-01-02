# ADR-3745. Plugins tell advancements of raids, cures, nests, catalysts and crafters

## Context

Plugins run raids, cures, bee nests, sculk catalysts and crafters, so the kernel does not know of the deeds that six vanilla triggers wait for ([#3745](https://github.com/orewyn/orewyn/issues/3745)).

## Decision

- `host:progress/write` gets one function for each trigger, as [ADR-0681](ADR-0681-plugins-tell-advancements-of-an-eye-of-ender.md) does for the eye of ender: `hero-of-the-village`, `voluntary-exile`, `cured-zombie-villager`, `bee-nest-destroyed`, `kill-mob-near-sculk-catalyst` and `crafter-recipe-crafted`.
- The host reads entities itself. A cure names the zombie and the villager by UUID while both are there.
- A catalyst names the dead mob by UUID. A player's kill leaves on the body what the mob was and the blow that killed it, which the call reads. The plugin states neither.
- A nest is broken and a crafter has used its ingredients when the plugin tells of them, so the plugin states the block state, the tool, the number of bees, the recipe and the stacks.

## Consequences

A catalyst has the second for which a body lies to tell of a death, and only a death by a player's blow counts: a mob that a player hurt and that something else killed does not. The facts of a nest and a crafter are as true as the plugin tells them.

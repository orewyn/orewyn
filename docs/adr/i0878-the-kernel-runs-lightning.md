# i0878. The kernel runs lightning

Status: accepted

## Context

A thunderstorm strikes lightning ([#878](https://github.com/orewyn/orewyn/issues/878)). A bolt lasts a few ticks, harms and changes entities, and changes blocks: fire, lightning rods and copper. Entities, the sky and the difficulty are the kernel's; blocks belong to the block and redstone providers, which a plugin may replace.

## Decision

The rules of where and how often lightning strikes are in `orewyn-shared`, with the weather, as the kernel must not use `vanilla`. The kernel picks where a bolt strikes, keeps its life and does what it does to entities. It tells the block providers what the bolt does to blocks through `BlockBehaviour::lightning` and `LiveBlocks::lightning`: `vanilla:blocks` starts fire and cleans copper, and `vanilla:redstone` powers the rod. A provider that leaves the hooks at their defaults is unaffected. What vanilla does is recorded in cases (`tests/vanilla/lightning`) and replayed.

## Consequences

The effects on entities are not replaceable by a plugin, and there is no event for a strike yet. Bolts and sprung traps live in memory and are gone after a restart, which lasts a few ticks for a bolt and leaves a trap horse as a plain mob.

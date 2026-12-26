# ADR-0427. The kernel runs lightning

## Context

A bolt lasts a few ticks, harms and changes entities, and changes blocks. Entities, sky and difficulty are the kernel's; blocks belong to block and redstone providers, which a plugin may replace.

## Decision

- The rules of where and how often lightning strikes are in `orewyn-shared`, with the weather, as the kernel must not use `vanilla`.
- The kernel picks where a bolt strikes, keeps its life and does what it does to entities.
- It tells the providers what the bolt does to blocks through `BlockBehaviour::lightning` and `LiveBlocks::lightning`: `vanilla:blocks` starts fire and cleans copper, and `vanilla:redstone` powers the rod. A provider that leaves the hooks at their defaults is unaffected.

## Consequences

- A plugin cannot replace the effects on entities.
- Bolts and sprung traps live in memory: a restart loses a bolt and leaves a trap horse as a plain mob.

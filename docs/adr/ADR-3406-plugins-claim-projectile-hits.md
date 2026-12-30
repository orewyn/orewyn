# ADR-3406. A plugin claims what a projectile does to a block

## Context

Vanilla's reactions of blocks to projectiles belong in Fallow ([ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md)). A cancel of `orewyn:world/projectile-hit` takes every effect of a hit, so it cannot replace only what the block does.

## Decision

`[plugin.blocks]` takes the hook `projectile-hit`, which runs in step as bone meal does. The plugin writes the blocks itself and answers with what only the core can do in the shooter's name: prime TNT, break with the loot of the projectile, or count a rung bell or a hit target.

## Consequences

The claim replaces the core's rule for that block even when the plugin fails. What a hit does apart from the block's own rule stays with the core: a shattered pot, a lit campfire, doused fire, the fire of a fireball and the gust of a wind charge.

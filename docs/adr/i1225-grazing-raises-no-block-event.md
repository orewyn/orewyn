# i1225. Grazing raises no block event

Status: accepted

## Context

A sheep that eats changes a block: grass turns into dirt, or a plant goes. The events of `orewyn:block` are for what blocks do by themselves, and a change that a plugin watches applies a tick later. Here the wool and the growth of the sheep hang on whether the block could be taken, so a late answer would have to reach back to the mob.

## Decision

The goal is part of the mind of the vanilla sheep ([ADR 0670](0670-the-vanilla-mobs-are-a-native-module.md)). The mind says when the head goes down and when the bite is, and the kernel changes the block at once. No event is raised.

## Consequences

The game rule `mob_griefing` keeps the grass of a world. A plugin cannot keep it in one place only. When plugins need that, one event for the blocks that mobs change covers grazing with the other mobs that take blocks.

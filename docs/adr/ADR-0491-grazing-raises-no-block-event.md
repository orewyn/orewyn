# ADR-0491. Grazing raises no block event

## Context

A sheep that eats changes a block, and its wool and growth depend on whether that block could be taken. A watched change applies a tick later, too late for the mob.

## Decision

The goal is part of the mind of the vanilla sheep ([ADR-0240](ADR-0240-the-vanilla-mobs-are-a-native-module.md)). The mind says when the head goes down and when the bite is, and the kernel changes the block at once, with no event.

## Consequences

The game rule `mob_griefing` keeps the grass of a world. A plugin cannot keep it in one place only.

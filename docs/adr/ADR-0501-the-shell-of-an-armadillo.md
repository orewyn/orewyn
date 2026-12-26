# ADR-0501. The shell of an armadillo

## Context

An armadillo has a memory of danger and four states that clients see, and damage depends on the state. The vanilla mobs reach the engine only through `orewyn_shared::world::mobs` ([ADR-0240](ADR-0240-the-vanilla-mobs-are-a-native-module.md)).

## Decision

- The mind keeps the memory of danger and a small state machine, the shared behaviour `curl`, not a goal: a curled mob runs no goal.
- It answers each step as `MobAction::curl`. The kernel writes the state into the entity data and plays the sound. That is the one copy that the kernel reads, for damage and food, and that is saved.
- A mob's senses say whether something alive hit it, whether it is curled, which undead mobs there are and which players frighten.
- A scute on its own uses the timer of an egg, as vanilla waits the same time for both.

## Consequences

A loaded armadillo starts open unless it is scared again.

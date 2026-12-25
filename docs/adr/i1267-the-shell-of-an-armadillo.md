# i1267. The shell of an armadillo

Status: accepted

## Context

An armadillo of vanilla has a brain with a sensor for what scares it, a memory of that danger, and four states that clients see. Damage depends on the state. The vanilla mobs run goals of a mind, which reach the engine only through `orewyn_shared::world::mobs` ([ADR 0670](0670-the-vanilla-mobs-are-a-native-module.md)).

## Decision

- The mind keeps the memory of danger and a small state machine, the shared behaviour `curl`, and not a goal: a curled mob runs no goal at all.
- It answers each step as `MobAction::curl`. The kernel writes the state into the entity data and plays the sound. That state is the one copy that the kernel reads, for damage and food, and that is saved.
- The senses of a mob say whether something alive hit it, whether it is curled, which undead mobs there are and which players frighten.
- A scute on its own uses the timer of an egg, as vanilla waits the same time for both.

## Consequences

Another mob that hides can set `curls`. A loaded armadillo starts open unless it is scared again. A brain for mobs would replace the goals and the state machine together.

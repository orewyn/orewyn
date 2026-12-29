# ADR-2870. The core runs mannequins

## Context

A vanilla mannequin is a living entity with no AI. Its health and whether it falls are its body, which [the line](../design/core.md#the-line) gives to the core. No provider of mobs knows it, so without the core it could not be hurt.

## Decision

The core gives a mannequin 20 health, the walking physics, and no despawning, drops or experience. `immovable` holds it as `NoAI` holds a mob. It shows its saved data as every entity does.

## Consequences

A plugin changes its health and `max_health` as for any mob, but not its skin or description after it spawns. A version of the game that changes the mannequin needs a change here.

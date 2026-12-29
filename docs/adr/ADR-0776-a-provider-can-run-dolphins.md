# ADR-0776. A provider can run dolphins

## Context

A dolphin had no body, so no mind was ticked for it. It swims as a fish does but breathes air, so neither the fish nor the axolotl ([ADR-0767](ADR-0767-a-provider-can-run-axolotls.md)) gives its body.

## Decision

- A dolphin has a body that moves as a fish in water. The instance never flops it or lets a current push it.
- It holds its breath under water for vanilla's 4,800 ticks, takes all of its air at the surface and drowns as other mobs do.
- A leap is the provider's, by the velocity that a jet pushes.
- Drying out, and all that a dolphin chooses to do, are the provider's.

## Consequences

- Its air is kept on the scale of a player, so vanilla loads a saved dolphin with less air than it can hold.
- In a world whose mobs do not run dolphins, one now falls, can be hurt and does nothing else.

# ADR-2883. The mind of a mob places and opens a shulker

## Context

Fallow's shulkers need to sit on any side of a block and to open. No mind was asked for a shulker, and nothing that it answered showed either.

## Decision

A shulker has a body that nothing moves, so its mind is asked for it, and only `teleport` moves it. `attach_face` and `peek` are keys of its looks ([ADR-0726](ADR-0726-the-provider-of-mobs-sets-how-they-look.md)). The body follows them: the box reaches out of the side as far as it peeks, a shut one has 20 points of armour, and a change of `peek` sounds as in vanilla.

## Consequences

The box has its new size at once, where vanilla opens a step each tick. A shut shulker does not turn arrows away, and it does not teleport by itself: both are behaviour of the provider or a later capability.

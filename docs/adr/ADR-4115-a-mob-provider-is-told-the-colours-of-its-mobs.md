# ADR-4115. A mob provider is told the colours of its mobs

## Context

The provider of `orewyn:mobs/api` can set the `color` look ([ADR-0726](ADR-0726-the-provider-of-mobs-sets-how-they-look.md)) but cannot read what a mob shows, so it cannot tell whether a dye changes a sheep, or mix the colours of a lamb's parents.

## Decision

- The senses of a mob carry `color`, the dye colour of a sheep or a dyed shulker, and `sheared`.
- The senses of a baby carry `parent_colors`, the colours of its two parents, until the provider gives it a `color`.
- The instance does not mix colours or dye sheep: that is the provider's.

## Consequences

- The colours of a collar are not told.
- `parent_colors` is not saved. A baby that unloads before its mind sets a colour keeps that of one parent.
- The bytes of `MobSense` change, so a provider is built again with this SDK.

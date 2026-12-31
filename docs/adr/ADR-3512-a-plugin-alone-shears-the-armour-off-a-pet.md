# ADR-3512: A plugin alone shears the armour off a pet

## Context

[ADR-3028](ADR-3028-the-owner-shears-the-armour-off-a-pet.md) had the instance take the armour off a pet. [ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md) gives that to Fallow, and [ADR-3506](ADR-3506-a-plugin-shears-gear-off-a-mob.md) gives a plugin what it needs for it.

## Decision

The instance takes no gear off a mob with shears. `BodyArmor::shears_off` is gone.

## Consequences

A mob provider that names `shears_off` has to drop it, and every mob provider has to be built again. Without a plugin such as `fallow:mobs`, the armour comes off only when it wears out or the mob dies.

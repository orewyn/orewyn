# ADR-3149. A totem saves a mob as it saves a player

## Context

In vanilla, a totem of undying saves any living entity. [ADR-0488](ADR-0488-the-totem-of-undying.md) built it for players only, and a mob that held one died.

## Decision

The kernel checks the hands of a mob where a blow leaves it with no health, after the plugins decided the damage and before anything hears of a death. The mob uses up the totem, keeps 1 health, loses its effects and gets those of the totem that its type takes. So `orewyn:world/entity-death` is not raised for a saved mob.

This stays in Orewyn, beside the players' totem: death protection is part of how a blow lands, which the kernel owns, and no plugin provides it.

## Consequences

The limits of ADR-0488 hold for mobs too: only the totem of undying protects, with vanilla's effects, and not from the void or a health of 0 that a plugin sets.

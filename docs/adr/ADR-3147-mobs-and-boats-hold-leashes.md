# ADR-3147. Mobs and boats hold leashes, and a mob that holds one is saved by its UUID

## Context

A sneaking player passes what they lead on to another entity, so a leash can end at a mob or a boat. [ADR-0394](ADR-0394-leash-knots-come-with-leashing.md) saves only the fence of a knot, and the kernel pulled every leash straight towards its holder.

## Decision

- The holder of a leash is a player, a knot, or anything that can be led itself. The kernel moves the leash, and `orewyn:player/leash-entity` names the mob or boat in `holder`, so a plugin can refuse it.
- A leash to a mob is saved as vanilla's `leash` with its `UUID`. A loaded one waits 100 ticks for its holder, then drops the lead, as vanilla does.
- What hangs from a ghast by four leashes is pulled by vanilla's springs. Every other leash keeps the straight pull.

## Consequences

- A plugin built against the older `leash-request` must be built again.
- A leash that a boat holds is not saved, because a boat has no UUID that lasts.
- A leash that a player holds is still not saved. One that vanilla saved is restored if that player is there within the 100 ticks.

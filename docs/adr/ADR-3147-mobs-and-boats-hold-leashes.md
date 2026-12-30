# ADR-3147. Plugins tie leashes to mobs and boats, and a mob that holds one is saved by its UUID

## Context

A leash can end at a mob or a boat, but no call of a plugin set one. [ADR-0394](ADR-0394-leash-knots-come-with-leashing.md) saves only the fence of a knot. What a click or a happy ghast makes of a leash is vanilla behaviour, which is a plugin's (orewyn/orewyn#3374).

## Decision

- `host:entities/any.leash` and `unleash` tie and untie the leash of a mob or boat by UUID. No lead is spent or dropped.
- With a player in whose name it happens, the plugins are asked as `orewyn:player/leash-entity` or `unleash-entity`, and the first names the mob or boat in `holder`.
- The kernel holds, pulls, saves and shows the leash. A leash to a mob is saved as vanilla's `leash` with its `UUID`. A loaded one waits 100 ticks for its holder, then drops the lead, as vanilla does.
- No click passes a leash on, and no holder has longer leashes or springs of its own.

## Consequences

- A plugin built against the older `leash-request` must be built again.
- A leash that a boat holds is not saved, because a boat has no UUID that lasts.
- A leash that a player holds is still not saved. One that vanilla saved is restored if that player is there within the 100 ticks.
- A plugin cannot yet read what a player or mob holds on a leash, nor pull a leash another way.

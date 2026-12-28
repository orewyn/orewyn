# ADR-0784. Plugins read the attributes of any entity

## Context

`host:entities/any` changed the attributes of a player or mob named by UUID but could not read them, so a plugin could not do vanilla's `attribute ... get` on another entity ([#2492](https://github.com/orewyn/orewyn/issues/2492), [ADR-0771](ADR-0771-plugins-change-attribute-modifiers.md)).

## Decision

- `host:entities/any` has `attribute` and `attribute-modifiers`, which only read, so decide may call them. They need no new permission.
- They answer from what the last tick published. The instance publishes the attributes of players and living entities once a plugin imports a call, and writes only what changed.
- The base of a mob is what a plugin set, else what the mob has of its own (`max_health`, the `movement_speed` and `jump_strength` that its provider gave it, the jump and step of a mob that walks), else the default of the attribute.
- For a mount, speed and jump are those that its riders are told.
- `max_health` of a mob whose type has none is an error.
- `movement_speed` has no default that is right for every mob, so it is an error for a mob that has none, rather than the speed of a player.

## Consequences

- A mob or player that appeared in this tick cannot be read until the next.
- Modifiers of items and effects are not listed, as for a player.

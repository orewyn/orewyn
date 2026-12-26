# ADR-0516. Plugins hear the damage and death of mobs

## Context

Plugins that port vanilla mobs need their damage and death, as they get those of players.

## Decision

- `orewyn:world/entity-damage` has the fields of `orewyn:player/damage`; `orewyn:world/entity-death` has `cancel`, `drops` and `experience`.
- They work as the player events do: a watched blow or death waits for the plugins, and nothing is built or queued when no plugin watches.
- A mob whose death is asked about has no health and takes no blow. Its spoils are rolled when the event is raised, and gear keeps its components unless a plugin changes its entry.

## Consequences

A watched blow lands one tick later. A watched death takes a tick more.

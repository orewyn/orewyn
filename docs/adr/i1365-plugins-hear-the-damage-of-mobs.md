# i1365. Plugins hear the damage and death of mobs

Status: accepted

## Context

Plugins hear of a player's damage and death, not of a mob's. Porting vanilla mobs into plugins needs both.

## Decision

`orewyn:world/entity-damage` has the fields of `orewyn:player/damage`; `orewyn:world/entity-death` has `cancel`, `drops` and `experience`. They work as the player events do: a watched blow or death waits for the plugins, and nothing is built or queued when no plugin watches. A mob whose death is asked about has no health and takes no blow; its spoils are rolled when the event is raised, and gear keeps its components unless a plugin changes its entry.

## Consequences

A watched blow lands one tick later, as for a player. A watched death takes a tick more.

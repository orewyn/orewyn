# ADR-0281. The sections of a loaded circuit are active

## Context

A signal can cross any distance within one tick, so a circuit between two far players must be active all along it.

## Decision

- A section is also active while a `full` chunk in it holds a circuit block and the section chains to the footprint of a player through such sections, each at most one section apart from the one before.
- A circuit block is one that a live block acts on. Each world counts them for each chunk as chunks load, unload and change.
- A circuit that no footprint reaches is not active. Entities and their drops run only in the footprints.

## Consequences

A lone receiver, such as a door, counts too. A chunk that loads in a tick joins at the next tick's prepare step. Block ticks run for the whole world on the tick thread.

# i0236. The sections of a loaded circuit are active

Status: accepted

## Context

A signal can cross any distance within one tick, so no merge buffer is wide enough for redstone
([ADR 0065](0065-region-merge-split-and-keys.md)). Only player footprints made sections active
([ADR 0064](0064-sections-and-footprints.md)), so a circuit between two far players crossed
sections that no region had.

## Decision

A section is also active while a `full` chunk in it holds a circuit block and the section chains
to the footprint of a player through such sections, each within the merge buffer of the one
before. A circuit block is one that a live block acts on, which today is what `vanilla:redstone`
handles. Each world counts them for each chunk as chunks load, unload and change, and the prepare
step gives the changed set of sections to the region map. Neighbouring active sections already
join into one region, so a circuit needs no connectivity search of its own.

A circuit that no footprint reaches opens no region. Entities and their drops run only in the
footprints, as before.

## Consequences

A loaded circuit that a player is near has one region. A lone receiver, such as a door, counts
too, so regions merge more often than signals need, and a merge or split that a circuit causes
runs the plugins' hooks as any other does. A chunk that loads in a tick joins the map at the next
tick's prepare step. Block ticks still run for the whole world on the tick thread; when they run
by region, they can rely on this rule.

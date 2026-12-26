# i1591. The reads of plugins are maps that take only what changed

Status: accepted

## Context

After each tick the kernel publishes what plugins read in the next one: their own entities, the values of every entity and the boxes that rays hit. It built each of the three from nothing. A plugin with 10,000 entities that stood still cost about 10 ms a tick, of which nothing changed.

A change of an entity can come from many places: over 100 call sites ask the entity table for an entity to change, and the store holds the components.

## Decision

- Each published map stays from tick to tick. The tick writes to it only what changed. An entity that did not change is not looked at.
- The entity table and the store record what changed, so no call site has to say so. What is handed out to be changed is compared with what was published, without a copy, and written only when it differs. `iter_mut_in_place` records nothing: it is for what neither a role nor a plugin reads.
- A chunk with placed entities is published again when it is a new chunk, which a weak pointer to the last one tells.
- The maps are `imbl::OrdMap`, updated in place. A clone costs nothing and shares what did not change, which a published view of the instance needs ([issue 1594](https://github.com/orewyn/orewyn/issues/1594)).
- A debug build builds each map again from nothing and compares it, every tick. A change that goes past the table and the store fails the tests.

## Consequences

- Publishing costs what changed, plus the players and the chunks with placed entities.
- What a plugin reads, and when, is as before.
- A new field of what plugins read must be compared as well as copied. The comparison of a debug build finds one that is not.
- A debug build does the old work and the new, so its tick times say nothing.
- One more dependency, `imbl` (MPL-2.0).

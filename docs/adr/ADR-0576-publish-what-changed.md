# ADR-0576. The reads of plugins are maps that take only what changed

## Context

After each tick the kernel publishes what plugins read in the next one: their own entities, the values of every entity and the boxes that rays hit. Entities change from over 100 call sites, and publishing must cost what changed, not what there is.

## Decision

- Each published map stays from tick to tick, and the tick writes to it only what changed.
- The entity table and the store record what changed, so no call site has to say so. What is handed out to be changed is compared with what was published, without a copy, and written only when it differs. `iter_mut_in_place` records nothing: it is for what neither a role nor a plugin reads.
- A chunk with placed entities is published again when it is a new chunk, which a weak pointer to the last one tells.
- The maps are `imbl::OrdMap` (MPL-2.0), updated in place. A clone costs nothing and shares what did not change.
- A debug build builds each map again from nothing and compares it, every tick.

## Consequences

- A new field of what plugins read must be compared as well as copied.
- A debug build's tick times say nothing.

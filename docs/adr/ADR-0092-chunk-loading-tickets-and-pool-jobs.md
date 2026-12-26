# ADR-0092. The kernel loads, saves and unloads chunks by tickets

## Context

The kernel drives the generator, storage and lighting of a world and stays free of generator code.

## Decision

- Players hold tickets on the square of `view-distance` chunks around the chunk they stand in. A ticketed chunk wants `full`.
- The kernel, not the generator, expands a ticket with the generator's `StatusPlan` into the chunks that the steps read. A lighting step reads the 3 by 3 chunks around at the last generated status.
- A chunk is asked from storage first. A chunk that storage cannot read is marked failed and is never generated over or saved. A chunk that storage lacks starts empty.
- A changed chunk has a higher version than its saved version. Saves run on a snapshot every `save-interval` ticks, when a chunk unloads and at shutdown.
- A chunk with no ticket for `unload-delay` ticks unloads once it is saved. A failed save keeps it loaded and is tried again.

## Consequences

A generator gets only the neighbours that its plan lists. A world with no storage never drops chunks.

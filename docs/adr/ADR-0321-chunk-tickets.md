# ADR-0321. Tickets keep chunks loaded as vanilla's levels say

## Context

Farms and chunk loaders need chunks that tick with no player near them, which vanilla does with tickets.

## Decision

- A ticket is a kind, a chunk and, for a kind that times out, the ticks left. It counts its chunks as a viewer does, with a smaller square, so loading, saving and unloading have one path.
- The reach of a kind comes from vanilla's level: a forced ticket (31) loads 2 chunks around, runs scheduled ticks 1 around and random ticks in its own chunk; a portal ticket (30) reaches one further and goes after 300 ticks.
- The ticking chunks of tickets are active, so dropped items run there.
- The save holds vanilla's `chunk_tickets.dat`. Entries of types that orewyn does not know stay as they are.
- `forceload` takes block columns as words, as `worldborder` does.
- A thrown ender pearl holds a ticket (level 31, 40 ticks), renewed in the chunk it is in on every tick that it is in the air.

## Consequences

The ticket of a pearl is not saved; the pearl is ([ADR-0464](ADR-0464-shots-are-saved-with-their-chunk.md)).

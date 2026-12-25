# i0415. Tickets keep chunks loaded as vanilla's levels say

Status: accepted

## Context

Farms and chunk loaders need chunks that tick with no player near them. Vanilla does this with tickets: `/forceload`, portals and thrown ender pearls each hold one, and `chunk_tickets.dat` of a dimension keeps those of the first two. orewyn loaded chunks around players only ([ADR 0115](0115-chunk-loading-tickets-and-pool-jobs.md)).

## Decision

- A ticket is a kind, a chunk and, for a portal, the ticks left. It counts its chunks as a viewer does, with a smaller square, so loading, saving and unloading have one path.
- The reach of a kind comes from vanilla's level: a forced ticket (31) loads 2 chunks around, runs scheduled ticks 1 around and random ticks in its own chunk; a portal ticket (30) reaches one further and goes after 300 ticks.
- The ticking chunks of tickets also count for regions, so region plugins and dropped items run there.
- The save holds vanilla's `chunk_tickets.dat`. Entries of types that orewyn does not know stay as they are.
- `forceload` takes block columns as words, as `worldborder` does.

The reach and the file were read from a 26.4.1 server, which also loads the file that orewyn writes.

## Consequences

A thrown ender pearl holds a third kind of ticket (level 31, 40 ticks), renewed in the chunk it is in on every tick that it is in the air. The ticket is not saved ([#640](https://github.com/orewyn/orewyn/issues/640)); the pearl is ([ADR i1124](i1124-shots-are-saved-with-their-chunk.md)).

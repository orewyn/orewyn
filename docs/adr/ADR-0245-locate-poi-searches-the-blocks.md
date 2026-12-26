# ADR-0245. `locate poi` searches the blocks, and saves keep every point of interest

## Context

Vanilla answers `locate poi` from an index that it keeps for every chunk in the `poi/` files.

## Decision

- Which block states are a point of interest, and the three tags of the types, are a table in `orewyn_shared`, checked against vanilla's data.
- A search looks at the blocks of the chunks in memory and asks storage for the others (`WorldStorage::points_of_interest`). Portals use the same search.
- `vanilla:anvil` writes every point of a chunk that it saves. A point that stays keeps its claims, and a record of a type that orewyn does not know stays.
- The command needs operator level 2, searches a fixed radius, and one search of a player runs at a time.

## Consequences

- Vanilla finds the beds and job sites of a save of orewyn without scanning the blocks.
- A chunk whose `poi/` entry holds only portals gains the other points when it is saved.
- The blocks in memory are searched on the tick thread. A chunk section whose palette holds no point costs no look at its blocks.

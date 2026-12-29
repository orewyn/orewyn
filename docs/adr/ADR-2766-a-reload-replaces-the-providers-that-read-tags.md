# ADR-2766. A reload of the data packs replaces the providers that read tags

## Context

[ADR-2267](ADR-2267-plugins-reload-the-data-packs.md) left `vanilla:blocks`, `vanilla:physics` and `vanilla:spawning` with the tags of the start. They resolve their tags into tables when they are made.

## Decision

A reload makes them again on its own thread, with the reader of the start. At the swap the kernel puts each new one where the old one is: in every world, in the worlds of players' movement, and in what temporary worlds are made from. A provider that the caller of the instance gave stays as it is.

## Consequences

- A reload reads the block, collision and spawn reports again, so it takes longer and needs memory for both sets until the swap.
- A plugin mob's spawn lists are asked for again after a reload.
- `vanilla:blocks`, `vanilla:physics` and `vanilla:spawning` keep nothing that a tick changes, so nothing is lost at the swap.

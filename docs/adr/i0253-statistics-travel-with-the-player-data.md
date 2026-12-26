# i0253. Statistics travel with the player data

Status: accepted

## Context

The counter store sat in `orewyn::vanilla::progress`, which the kernel may not use. The kernel sees what players do, so the kernel counts. The counters must be saved when the player is, and a replay must join with the same ones.

## Decision

The counter store is `orewyn::model::statistics`, neutral data keyed by full identifiers. `SavedPlayer` carries it, so the join, leave, autosave, shutdown and replay paths of the player data serve it, and `vanilla:anvil` writes it as `players/stats/<uuid>.json` in the default world. A client that asks gets what changed since it last asked, all of it after a join, as in vanilla. Only the edge maps names to registry IDs. `RequestStatistics` raises no plugin event.

`PlayerStore::statistics` reads the counters of a player who has no player data, so that deleting it does not wipe them.

## Consequences

Scoreboard criteria (weather and sleep milestone) read the kernel's counters. Counting costs one map lookup for each counted thing and five for each player and tick. Plugins cannot read the counters yet.

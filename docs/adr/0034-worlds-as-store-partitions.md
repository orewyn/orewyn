# 0034. Worlds are store partitions, and a partition is a membership list

Status: accepted

## Context

The world plugins prompt asks for one store partition for each world, so that the parallel regions milestone can split a world into regions without a change to the plugin API. A player entity keeps its 64-bit ID when it moves, and its components move with it. An instance-scope query returns the rows of all worlds where the plugin is enabled, in stable entity-ID order.

Physically separate stores would make each instance-scope query merge rows from several stores, and every write column would need a store for each row.

## Decision

- Each component type stays one array sorted by entity ID. The partition is a map from entity to world in the kernel (`members`) and a directory of worlds and players that plugins can read (`Worlds`). A move changes the membership, sets the `host:player/world` component and bumps the store's layout version, so every query recomputes its rows.
- A query keeps only the rows whose entity a plugin sees: a world copy sees its own world, an instance-scope plugin sees the worlds that its `worlds` list selects. The rows stay in entity-ID order. A test proves that the rows of all copies are the rows of the instance, with no row twice.
- A write column has one row for each row of the query, so a copy cannot name an entity that it did not get. A write with another row count is refused, and the log names the plugin and the world.
- `ponytail:` this is a partition by membership, not by storage. Upgrade path: the parallel regions milestone keys the same membership by region, and can give each region its own arrays when the merge cost is known. The plugin API does not change, because plugins see rows and handles only.
- A world handle is a handle in the same table as player handles (`world-handle` in `host:types`). Both kinds go stale when their target goes.
- `host:player/world` holds the world handle of each player. An instance-scope plugin reads it with a query, like the other `host:player/*` components, with the permission `host:players/read`.

## Consequences

Moving a player is cheap: no component is copied. A query over a store with many worlds filters by membership, so its cost is linear in the rows of the components it names, not in the rows of one world. If that cost matters, the parallel regions milestone can index rows by region.

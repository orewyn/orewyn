# ADR-0031. Partition the store by world through membership

## Context

Separate stores for each world would make every query merge rows and every write column pick a store.

## Decision

- Each component type is one array sorted by entity ID. A map in the kernel says which world an entity is in.
- A player keeps its 64-bit entity ID and components when it moves; a move changes the membership and the `host:player/world` component.
- A write column has one row for each row of the query, so a plugin cannot name an entity that it did not get. A write with another row count is refused, with the plugin in the log.
- A world handle is a handle in the same table as player handles, and it goes stale when the world unloads.
- `host:player/world` holds the world handle of each player, read with a query under the permission `host:players/read`.

## Consequences

Moving a player copies no component.

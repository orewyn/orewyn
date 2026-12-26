# ADR-0301. Players of a lost game instance move along a fallback order

## Context

A game instance can die or hang, and the proxy runs no world, so it cannot hold its players itself.

## Decision

- Lost means that the link ended. A dead process closes it at once, and the link's idle timeout of 30 seconds ends it for a hung one. There is no second health check.
- The players stay in play, frozen, and the proxy asks the instances of `cluster.fallback` in order, again and again, with the same ask as a [switch](ADR-0294-switching-instances.md). The default is every linked game instance by name.
- After 60 seconds the player is disconnected with a reason. This is longer than the 25 seconds after which the service instance gives up the players of a silent instance.
- A holding world is a game instance that the admin puts last in the order.
- A game instance that disconnects a player itself, such as on a clean stop, decides: the player is not moved.

## Consequences

- A player without a service instance has the data of the instance that they land on.
- A holding instance without `cluster.service` takes players at once, before the service would give them to another.
- A lost external instance ends the connection: the proxy cannot tell its crash from a kick.
- A plugin of the proxy cannot pick the fallback.

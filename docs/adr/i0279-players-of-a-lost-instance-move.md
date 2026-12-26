# i0279. Players of a lost game instance move along a fallback order

Status: accepted

## Context

A proxy disconnected the players of a game instance whose link ended. The [failover milestone](../milestones/failover.md) asks for them to stand in a fallback or a holding world within a stated time. The proxy runs no world, so it cannot hold anyone itself.

## Decision

- Lost means that the link ended. A dead process closes it at once, and the link's idle timeout of 30 seconds ends it for a hung one. There is no second health check beside it.
- The players stay in play, frozen, and the proxy asks the instances of `cluster.fallback` in order, again and again, with the same ask as a [switch](i0268-switching-instances.md). The default is every linked game instance by name.
- The stated time is 60 seconds, after which the player is disconnected with a reason. It is longer than the 25 seconds after which the [service instance](i1093-the-service-hands-a-key-to-one-instance.md) gives up the players of a silent instance.
- A holding world is a game instance that the admin puts last in the order. No new kind of world or instance is added.
- A game instance that disconnects a player itself, such as on a clean stop, decides: the player is not moved. Draining is its own feature.

## Consequences

- A player without a service instance has the data of the instance that they land on.
- A holding instance without `cluster.service` takes players at once, before the service would give them to another.
- A lost external instance still ends the connection: the proxy cannot tell its crash from a kick.
- A plugin of the proxy cannot pick the fallback yet. An event for it can be added without changing the order.

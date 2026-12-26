# i1227. A stopping proxy transfers its players

Status: accepted

## Context

A cluster upgrades one instance at a time ([failover milestone](../milestones/failover.md)). A game instance's players can stay on their connection, which the proxy holds. A proxy's players cannot: the connection ends with the process. Java clients from 1.20.5 on take a transfer packet and connect to the address in it.

## Decision

- `cluster.transfer-to`, a `host:port`, is the address that a proxy sends its players to when it stops. It is off by default.
- The proxy stops taking connections and sends each player in play the transfer instead of the shutdown reason.
- The address is the admin's to choose, the load balancer or another proxy. The proxy does not choose one itself: it does not know the other proxies, nor how clients reach them.
- The proxy that takes over needs `allow-transfers`, as for every transfer.
- No proof of the old session travels with the client. The player logs in as anyone does.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: nothing new is read from a peer. The key is read from the config file.
- Cost to a peer: none; one packet for each player, once.
- Silence: a client that does not take the packet is closed within the shutdown's limits.
- Panics: an address that is not a host and a port refuses the start.
- Default: off. An admin who turns `allow-transfers` on lets clients say that they were transferred, which the login does not trust for anything.
- Logs: nothing new.

No new queue.

## Consequences

- A proxy is restarted or upgraded without a player having to reconnect by hand.
- The player may arrive on another game instance than before. Upgrade path: the new proxy asks the game instances where the player last was. A cookie would not do, as the client can write it.
- Players on external instances, and players who are logging in or moving, are disconnected.

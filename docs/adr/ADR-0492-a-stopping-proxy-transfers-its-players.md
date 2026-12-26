# ADR-0492. A stopping proxy transfers its players

## Context

A proxy's players lose their connection when it stops. Java clients from 1.20.5 on take a transfer packet and connect to the address in it.

## Decision

- `cluster.transfer-to`, a `host:port`, is the address that a stopping proxy sends its players to. It is off by default. A value that is not a host and a port refuses the start.
- The proxy stops taking connections and sends each player in play the transfer instead of the shutdown reason.
- The admin chooses the address, the load balancer or another proxy. A proxy does not know the others or how clients reach them.
- The proxy that takes over needs `allow-transfers`.
- No proof of the old session travels with the client: the player logs in as anyone does, and the login trusts nothing about a transfer.

## Consequences

- A player may arrive on another game instance than before.
- Players on external instances, and players who are logging in or moving, are disconnected.

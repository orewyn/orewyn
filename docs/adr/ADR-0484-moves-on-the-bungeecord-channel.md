# ADR-0484. A proxy moves players of an external instance on `Connect`

## Context

No orewyn code runs on an external instance ([ADR-0298](ADR-0298-switching-to-external-instances.md)). Lobby plugins of Paper move players with the plugin message `Connect` on the channel `BungeeCord` (`bungeecord:main` on the wire).

## Decision

- The proxy answers `Connect` of an external instance in play and moves the player as for any other move. The name is one of `cluster.games` or `cluster.external`.
- The proxy registers the channel (`minecraft:register`) on an external instance when its configuration starts, because Paper drops messages on unregistered channels.
- The channel is the proxy's: nothing on it reaches the client from an external instance, and a client's message on it does not reach the instance, where a plugin would take it as the proxy's word.
- Only `Connect` is answered, not the other messages of BungeeCord.
- Security: one message is within the relay's frame limit; an unreadable one is dropped. The admin trusts the external instances that the config names, one move waits at a time, and the new instance still checks each player.

## Consequences

A plugin of an external instance cannot move a player of another instance and learns nothing of the cluster.

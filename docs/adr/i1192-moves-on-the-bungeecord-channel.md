# i1192. Moves that a plugin of an external instance asks for

Status: accepted

## Context

No orewyn code runs on an external instance, so only an operator of the proxy could move a player off one ([ADR i0273](i0273-switching-to-external-instances.md)). Lobby plugins of Paper move players with a plugin message to their proxy: `Connect` and a name on the channel `BungeeCord`, which Paper names `bungeecord:main` on the wire ([Paper's documentation](https://docs.papermc.io/paper/dev/plugin-messaging/)). BungeeCord defined it and Velocity answers it too.

## Decision

- **The proxy answers `Connect`** of an external instance in play, and moves the player as for any other move. The name is one of `cluster.games` or `cluster.external`.
- **The proxy registers the channel** (`minecraft:register`) on an external instance when its configuration starts, because Paper drops a plugin's message on a channel that the other side never registered.
- **The channel is the proxy's.** Nothing on it reaches the client from an external instance, and a client's message on it does not reach the instance: a plugin there takes what arrives on it as the proxy's word.
- **Only `Connect`.** The other messages of BungeeCord ask for player lists, addresses or actions on other players; each is added when someone needs it.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: one message of an instance, within the frame limit that the relay already had. It holds two strings of at most 65535 bytes.
- Cost to a peer: a move is asked for by an external instance, which the admin named and trusts, and one waits at a time.
- Silence: as for every move (ADR i0273).
- Panics: none; a message that cannot be read is dropped.
- Default: an external instance can move the players who are on it, to instances that the proxy's config names. The new instance still checks each one.
- Logs: as for every move.

## Consequences

- Lobby plugins that send `Connect` work unchanged.
- A plugin of an external instance cannot move a player of another instance, and learns nothing of the cluster.

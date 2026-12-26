# i0280. The newest login wins across proxies

Status: accepted

## Context

Two proxies behind a load balancer must never accept one player twice ([failover milestone](../milestones/failover.md)). Each proxy knows its own connections only, and a player whose proxy died or hangs must get back in at once. A vanilla server ends the older connection of a player who logs in again.

## Decision

The newest login wins, and the instances that already decide who holds a player end the older stay. The proxies share nothing with each other.

- **Same game instance.** It knows which link holds each player. A join through another link ends the earlier stay, whose proxy gets a kick with `multiplayer.disconnect.duplicate_login`.
- **Another game instance.** With a [service instance](i1093-the-service-hands-a-key-to-one-instance.md), the join claims the player and marks the claim as a join. If another instance holds the player, the service sends it `Wanted`. That instance ends the stay itself: it kicks, lets the kernel save and remove the player, and releases. It does not wait for the proxy, which may be dead or hung. The claimant's next try gets the player.
- A claim that only gives back what a restarted instance held is not marked, so it ends no stay.
- `Wanted` goes out before later answers on the same link, so a holder reads it before it can have claimed the player again.
- A link older than version 12 gets no `Wanted`; the join waits as before.

A registry of logins in the service was not needed: the claims of [ADR i1094](i1094-a-game-instance-holds-its-players.md) already name the one holder.

## Security

The [questions of security.md](../design/security.md#before-you-merge-a-change):

- Largest input: a key of a link message, only from the service instance, which the game instance already trusts with its players.
- Cost to a peer: one message for each claim of a held player, which a claimant repeats at most once a second after a short start.
- Silence: nothing new waits. The queue of wanted players is bounded, and one left out is asked for again.
- Panics: the messages are read by the decoder of the proxy's messages.
- Default: nothing to configure. Whoever can log in as a player can end their session, as on a vanilla server.
- Logs: nothing new.

## Consequences

- A login ends the player's session on any instance of the cluster, within about a second.
- Without a service instance, game instances do not know of each other's players, so one player can be on two of them.
- `Wanted` says nothing of which login is newer. A join that still waits can, within a second, end a login that came after it on the holder; only one of them ever plays.
- Proxies with the same game instances show the same tab list ([ADR i1135](i1135-one-player-list-for-a-proxy.md)). The player count and names of a server list stay each proxy's own.

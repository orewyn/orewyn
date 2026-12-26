# ADR-0302. The newest login wins across proxies

## Context

Two proxies must never accept one player twice, and a player whose proxy died or hangs must get back in at once. A vanilla server ends the older connection of a player who logs in again.

## Decision

The newest login wins, and the instances that already decide who holds a player end the older stay. The proxies share nothing with each other, and there is no registry of logins beside the claims on players.

- **Same game instance.** A join through another link ends the earlier stay, whose proxy gets a kick with `multiplayer.disconnect.duplicate_login`.
- **Another game instance.** With a service instance, the join claims the player ([ADR-0458](ADR-0458-a-game-instance-holds-its-players.md)) and marks the claim as a join. If another instance holds the player, the service sends it `Wanted`. That instance ends the stay itself: it kicks, lets the kernel save and remove the player, and releases. It does not wait for the proxy. The claimant's next try gets the player.
- A claim that only gives back what a restarted instance held is not marked, so it ends no stay.
- `Wanted` goes out before later answers on the same link, so a holder reads it before it can have claimed the player again.

## Consequences

- A login ends the player's session on any instance of the cluster, within about a second.
- Without a service instance, game instances do not know of each other's players, so one player can be on two of them.
- `Wanted` says nothing of which login is newer. A join that still waits can, within a second, end a login that came after it on the holder; only one of them ever plays.
- The player count and names of a server list are each proxy's own.

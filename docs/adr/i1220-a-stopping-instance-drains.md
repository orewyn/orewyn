# i1220. A game instance that stops has its players moved first

Status: accepted

## Context

The [failover milestone](../milestones/failover.md) asks to stop an instance without dropping players, as one operation that a command, a signal and a rolling upgrade share. A game instance that stopped closed its link, so the proxy took it for [lost](i0279-players-of-a-lost-instance-move.md): its players moved while it was still saving them, read that it was gone, and new players could be sent to it until the link ended.

## Decision

- Every clean stop of a game instance drains: there is no command of its own. `stop`, the management protocol and `SIGTERM` all end in the same shutdown.
- The instance sends `Draining` on each link. The proxy gives it no more players, takes each of its players off it, and moves them as players of a lost instance, along `cluster.fallback`.
- The instance stops once the proxies have taken their players, or after 10 seconds. Until then it refuses logins and closes joins that were on the way.
- The message is in link version 16. A proxy of the release before is not sent it, and moves the players when the link ends.

## Consequences

- A kernel saves and releases each player as for a player who leaves, before it stops.
- With one game instance, players wait at the proxy, and the restarted instance takes them back if it links within the 60 seconds of i0279.
- A plugin of the proxy cannot pick where drained players go, as for lost ones.
- A proxy that stops [transfers its players](i1227-a-stopping-proxy-transfers-its-players.md). Stopping the service instance is not covered.

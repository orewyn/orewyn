# ADR-0489. A game instance that stops has its players moved first

## Context

A proxy that only sees the link close treats a stopping game instance as lost ([ADR-0301](ADR-0301-players-of-a-lost-instance-move.md)): players move while it is still saving them, and new ones can be sent to it.

## Decision

- Every clean stop of a game instance drains, with no command of its own: `stop`, the management protocol and `SIGTERM` end in the same shutdown.
- The instance sends `Draining` on each link. The proxy gives it no more players, takes each of its players off it and moves them along `cluster.fallback`, as players of a lost instance.
- The instance stops once the proxies have taken their players, or after 10 seconds. Until then it refuses logins and closes joins that were on the way.

## Consequences

- With one game instance, players wait at the proxy, and the restarted instance takes them back if it links within the time that ADR-0301 gives.
- A plugin of the proxy cannot pick where drained players go.
- A proxy that stops transfers its players ([ADR-0492](ADR-0492-a-stopping-proxy-transfers-its-players.md)). Stopping the service instance is not covered.

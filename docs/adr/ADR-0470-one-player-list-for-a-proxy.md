# ADR-0470. One player list for a proxy

## Context

A player behind a proxy should see everyone on it, and a plugin that unlists a player on one instance must still hold on the others.

## Decision

- The game instance publishes the list as everyone sees it: each player that no plugin unlisted from everyone, with the name and order that plugins set for everyone. What a plugin sets for one viewer stays on that instance.
- Changes cross the link as `Listed` and `Unlisted`, in order. An entry carries the name and profile properties.
- The proxy merges: its edge adds to each client's list the players of the other game instances. The entries of the client's own game instance win, so its plugins decide what its players see of each other.
- No cluster service is needed.
- Security: the messages cross the authenticated link only. The proxy keeps at most one entry for each player of a game instance and drops them with the link.

## Consequences

- Players of another game instance show no latency and no team, and an unlisting for one viewer does not reach them.
- The server list and `/list` cover one instance.

# i1135. One player list for a proxy

Status: accepted

## Context

A proxy's player list showed the players of one game instance, because each kernel lists only its own. A player behind a proxy should see everyone on it, and a plugin that unlists a player on one instance must still hold on the others.

## Decision

- **The game instance publishes the list as everyone sees it.** It holds each player that no plugin unlisted from everyone, with the name and order that plugins set for everyone. What a plugin sets for one viewer stays on that instance.
- **Changes cross the link** as `Listed` and `Unlisted` (version 11), in order. An entry carries the name and profile properties, so a proxy needs no earlier card. A proxy of the previous version gets neither.
- **The proxy merges, not the game instances.** Its edge keeps the lists of its game instances and adds those of the others to each client's list. The entries of the client's own game instance win, so its plugins still decide what its players see of each other.
- **No cluster service is needed.** A proxy already links every game instance that its players can be on.

## Security

The messages cross the authenticated link only, and the properties are those that a proxy sent at the login. A game instance already decides what a proxy's clients show. The proxy keeps at most one entry for each player of a game instance and drops them with the link.

## Consequences

- Players of another game instance show no latency and no team, and an unlisting for one viewer does not reach them.
- The server list, `/list`, chat and private messages still cover one instance; chat is [#276](https://github.com/orewyn/orewyn/issues/276).

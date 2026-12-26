# ADR-0402. A game instance tells a proxy about players of other proxies

## Context

A proxy builds what its clients see ([ADR-0293](ADR-0293-the-client-view-in-the-proxy.md)) and shows a player from their profile, which it has only for its own logins.

## Decision

- A `Joined` message carries the profile properties, such as skin textures. Before a command that lists or spawns a player of another link, the game instance sends a `Player` message with their name, properties and skin parts.
- The card is sent in the stream of the player who is shown, by the same task as the command, so it is always first. A proxy learns only of a player whom one of its own players is shown: a player whom a plugin hides stays unknown to it.
- Each proxy numbers entities for its own clients, so no entity ID travels.
- When an unlisted player holds no link any more, the game instance sends `PlayerGone` with the stay number of the card, so a late one forgets nothing of a later stay.
- The server list names and counts the players of that proxy only.
- The messages cross the authenticated link only. The edge truncates the properties to the protocol's limits. A link carries at most one card for each stay and viewer, so backpressure holds. A proxy keeps one card for each player of another proxy and drops them all with the link.

## Consequences

- A player who leaves while nobody of a proxy can see them stays in that proxy's memory until they join again or the link ends.

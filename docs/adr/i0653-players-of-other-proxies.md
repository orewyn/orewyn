# i0653. Players of other proxies

Status: accepted

## Context

A proxy's edge builds what its clients see ([ADR i0267](i0267-the-client-view-in-the-proxy.md)), and it shows a player from their profile. It knew the profiles of its own logins only, so it skipped a player of another proxy of the same game instance.

## Decision

- **The game instance tells the proxy.** A `Joined` message carries the profile properties, such as the skin textures. Before a command that lists or spawns a player of another link, the game instance sends a `Player` message with their name, properties and skin parts.
- **It is sent in the stream of the player who is shown.** The same task sends the card and the command, so the card is always first, and a proxy only learns of a player whom one of its own players is shown: a player whom a plugin hides stays unknown to it.
- **The proxy numbers the entity.** Each proxy gives entity IDs to its own clients, so none travels and two proxies cannot collide.
- **A stay number ends the card.** When an unlisted player holds no link any more, the game instance sends `PlayerGone` with the stay of the card, so a late one forgets nothing of a later stay.
- **The server list stays the proxy's.** It names and counts the players of that proxy only.
- **Version 4** adds the two messages. An older proxy gets neither and skips these players as before.

A cluster service that keeps the player list ([#275](https://github.com/orewyn/orewyn/issues/275), [#276](https://github.com/orewyn/orewyn/issues/276)) was not needed: the game instance already knows everyone it shows.

## Security

The messages cross the authenticated link only. The properties come from the proxy, which the game instance already trusts for who a player is, and the edge truncates them to the protocol's limits. A link carries at most one card for each stay and viewer, in the viewer's command stream, so backpressure holds. A proxy keeps one card for each player of another proxy and drops them all with the link.

## Consequences

A player who leaves while nobody of a proxy can see them stays in that proxy's memory until they join again or the link ends.

# ADR-0826. A game instance sends its tags to the proxy

## Context

A proxy builds the registry and tag packets of each game instance's edge from its own copy of the vanilla data ([ADR-0293](ADR-0293-the-client-view-in-the-proxy.md)). The data packs of a world change the tags ([ADR-0708](ADR-0708-data-packs-give-what-vanilla-reloads.md)), and only the game instance has that world.

## Decision

The view of the worlds that a game instance sends on the link carries every tag that clients are sent. The proxy builds the edge of that game instance with them. The field has a default, so the link version stays ([ADR-0291](ADR-0291-messages-on-the-link.md)).

## Consequences

- Each game instance can have its own data packs. A player who moves between instances goes through configuration ([ADR-0294](ADR-0294-switching-instances.md)) and gets the tags of the new one.
- A proxy of the last release ignores the field and sends vanilla's tags. A game instance of the last release sends none, and the proxy sends vanilla's.
- The view holds all tags, also vanilla's, and goes again when a spawn point moves.
- The registries still come from the proxy's vanilla data: data packs add no entries to them.

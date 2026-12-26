# ADR-0294. Switching a player between game instances

## Context

A player moves between game instances without a reconnect. The client must forget the old world whole, and worlds, dimension types and registries may differ between instances.

## Decision

- **The client goes back to configuration.** The proxy sends `start_configuration`, then the configuration state and the join of the new game instance. A `respawn` packet would keep the entity list, the scoreboard and the tab list.
- **One edge for each linked game instance.** A connection moves from one edge to another. The edges share what makes a player one player on the proxy: the connection, the entity IDs, the player count and the login limit (`edge::shared`).
- **The new instance is asked first.** The proxy raises a login on it, with a new signed identity, while the player plays on. A refusal (ban, whitelist, full, plugin) is shown to the player, who stays. Only after an accept does the player leave the old instance.
- **A new player goes to the first linked game instance by name**, unless a plugin chooses.
- **The game instance asks, the proxy decides.** `/instance <name> [<players>]`, operator level 2, on a game instance, queues `Travel::Switch` as a client command on the link; the proxy knows the names and answers an unknown one. On an external instance the proxy takes the command itself ([ADR-0298](ADR-0298-switching-to-external-instances.md)).

## Consequences

- The client shows the loading screen during a switch. Chat and the resource pack of the proxy stay; boss bars, titles and the tab list header are cleared.

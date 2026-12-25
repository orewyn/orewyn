# i0268. Switching a player between game instances

Status: accepted

## Context

The [proxy holds the client view](i0267-the-client-view-in-the-proxy.md) and links every game instance, but it sent every player to one of them. A player has to reach the others, and move between them without a reconnect. The client must forget the old world whole: its entities, chunks, boss bars, scoreboard and tab list. Worlds, dimension types and registries may differ between game instances.

## Decision

- **The client goes back to configuration.** The proxy sends `start_configuration`, then the configuration state and the join of the new game instance, as at the first join. The client discards the old level itself. A `respawn` packet would keep the entity list, the scoreboard and the tab list, and the edge would have to take each back.
- **One edge for each linked game instance.** A connection moves from one edge to another. What makes a player one player on the proxy is shared by the edges: the connection of each, the entity IDs, the player count and the login limit (`edge::shared`).
- **The new instance is asked first.** The proxy raises a login on it, with a new signed identity, while the player plays on. A refusal (ban, whitelist, full, plugin) is shown to the player, who stays. Only after an accept does the player leave the old instance.
- **A new player goes to the first linked game instance by name**, so one that is down is passed over.
- **The game instance asks, the proxy decides.** `/instance <name> [<players>]`, operator level 2, on a game instance, queues `Travel::Switch` as a client command on the link; the proxy knows the names and answers an unknown one. The command is called `instance`, as [the glossary](../glossary.md) names them, and it exists on game instances only; on an external instance the proxy takes it itself ([ADR i0273](i0273-switching-to-external-instances.md)).
- **The messages stay version 1.** `Travel::Switch` is a new variant, but no release has sent version 1 yet.

## Consequences

- The client shows the loading screen during a switch. Chat stays, and so does the resource pack of the proxy; boss bars, titles and the tab list header are cleared.
- The new instance gets the cookies that its plugins list, asked for in play ([ADR i0719](i0719-plugins-move-players.md)).
- Player data is each game instance's own until the cluster service keeps it ([#275](https://github.com/orewyn/orewyn/issues/275)).
- A lost link still disconnects its players ([#279](https://github.com/orewyn/orewyn/issues/279)). Plugins switch players too ([ADR i0719](i0719-plugins-move-players.md)).

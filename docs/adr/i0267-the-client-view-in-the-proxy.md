# i0267. The client view in the proxy

Status: accepted

## Context

A proxy and a game instance exchange [what the edge and the kernel exchange](i0265-messages-on-the-link.md), but the proxy had no edge, so no player could join through it. The edge holds what a client has seen: its entity IDs, its chunks, its menus and the frames that are encoded for it.

## Decision

- **A proxy runs the standalone edge over the link.** There is one edge code path: only the other end of `model::EdgeLink` differs. The entity ID map, the loaded chunks and the frame caches of the edge are the proxy's client view. A client gets the same packets as from a standalone instance.
- **The proxy reads the vanilla data itself.** Registries, block states and item IDs come from its `data-dir`, so a link carries none of them. The game instance says what its own config and worlds decide, in a `World` message: the protocol version, the world that players join, the spawn points and dimension types, and the view and simulation distances. It sends one when the link is up and again when it changes. A proxy refuses a game instance of another protocol version.
- **The edge belongs to one link.** It is made when the first `World` message arrives and dropped when the link ends, with its players. While there is none, the proxy closes new connections.
- **Players go to the first game instance of `cluster.games` by name.** Routing is [#268](https://github.com/orewyn/orewyn/issues/268).
- **Players share one copy of a chunk and of an entity update**, so the proxy encodes each once, and each stay keeps the chunks that its client has. The link still carries a copy for each player.
- **What a player reads before play is the proxy's**: the message of the day, the icon, the code of conduct, the resource pack, forwarding, `online-mode` and the player count of the status.
- **Both ends check bans and the whitelist.** The proxy checks its own lists, as any edge does; the game instance checks its lists for each login of a link, because `ban` and `whitelist` change them there.

## Consequences

- A proxy needs the extracted vanilla data, as a standalone instance does.
- Memory on a proxy grows with the chunks in view, once for all players who see the same.
- A proxy knows the profiles of its own players from its logins. The game instance tells it of the players of other proxies ([ADR i0653](i0653-players-of-other-proxies.md)).
- The proxy's `ops.json` decides what its edge allows an operator, the game instance's what commands allow. One list for a cluster is [#276](https://github.com/orewyn/orewyn/issues/276).

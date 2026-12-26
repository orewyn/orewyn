# ADR-0293. The client view is in the proxy

## Context

The edge holds what a client has seen: its entity IDs, its chunks, its menus and the frames that are encoded for it.

## Decision

- **A proxy runs the standalone edge over the link.** There is one edge code path: only the other end of `model::EdgeLink` differs. A client gets the same packets as from a standalone instance.
- **The proxy reads the vanilla data itself** from its `data-dir`, so a link carries no registries, block states or item IDs. The game instance says what its own config and worlds decide, in a `World` message: the protocol version, the world that players join, the spawn points and dimension types, and the view and simulation distances. It sends one when the link is up and again when it changes. A proxy refuses a game instance of another protocol version.
- **The edge belongs to one link.** It is made when the first `World` message arrives and dropped when the link ends. While there is none, the proxy closes new connections.
- **Players share one copy of a chunk and of an entity update**, so the proxy encodes each once, and each stay keeps the chunks that its client has.
- **What a player reads before play is the proxy's**: the message of the day, the icon, the code of conduct, the resource pack, forwarding, `online-mode` and the player count of the status.
- **Both ends check bans and the whitelist.** The proxy checks its own lists; the game instance checks its lists for each login of a link, because `ban` and `whitelist` change them there.

## Consequences

- A proxy needs the extracted vanilla data.
- Memory on a proxy grows with the chunks in view, once for all players who see the same. The link carries a copy for each player.
- The proxy's `ops.json` decides what its edge allows an operator, the game instance's what commands allow.

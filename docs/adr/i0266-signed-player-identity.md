# i0266. Signed player identity

Status: accepted

## Context

The [messages between a proxy and a game instance](i0265-messages-on-the-link.md) took the proxy's plain word for who a player is. [Signed tokens](0163-signed-identity-tokens.md) existed, but nothing sent them. The messages need to carry one, and the game instance needs to check it.

## Decision

- **Identity enters only as a token.** `ToGame::Login` holds a `PlayerIdentity`, the profile and the client's address, as the bytes of a `net::link::token`; it has no field for a plain profile.
- **Only an accepted login joins.** `ToGame::Joined` names the player by UUID and uses up one accepted login of that link, with the identity that was signed. A join without one is answered with `ToProxy::Closed`. A second token on the join would expire on a slow link and leave the login's place taken.
- **One `ReplayGuard` for each game instance, across all its links**, so a token used on one link is refused on every other. It has the default `Window`: at most 30 seconds old and 5 seconds ahead.
- **A game instance refuses every token issued up to 5 seconds after its start**, because it cannot know what the memory before a restart accepted. Logins in that moment are refused.
- **A refused login gets a disconnect reason.**
- **The message version stays 1.** The messages changed, but no release has sent version 1 ([ADR i0265](i0265-messages-on-the-link.md)).

## Consequences

- The link already uses mutual TLS with the same key, so the signature does not protect against whoever holds a proxy's key: they can sign any identity. It binds an identity to one game instance, one use and a short time.
- The clocks of proxy and game hosts must agree within seconds.
- For a few seconds after a game instance starts, logins to it fail, for longer from a proxy whose clock runs behind.

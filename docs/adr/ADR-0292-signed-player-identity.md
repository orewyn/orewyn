# ADR-0292. Signed player identity

## Context

A game instance must not take a proxy's plain word for who a player is.

## Decision

- **Identity enters only as a token.** `ToGame::Login` holds a `PlayerIdentity`, the profile and the client's address, as the bytes of a `net::link::token`; it has no field for a plain profile.
- **Only an accepted login joins.** `ToGame::Joined` names the player by UUID and uses up one accepted login of that link, with the identity that was signed. A join without one is answered with `ToProxy::Closed`. The join carries no second token, which would expire on a slow link and leave the login's place taken.
- **One `ReplayGuard` for each game instance, across all its links**, so a token used on one link is refused on every other. A token is at most 30 seconds old and 5 seconds ahead.
- **A game instance refuses every token issued up to 5 seconds after its start**, because it cannot know what the memory before a restart accepted.
- **A refused login gets a disconnect reason.**

## Consequences

- The link already uses mutual TLS with the same key, so the signature does not protect against whoever holds a proxy's key: they can sign any identity. It binds an identity to one game instance, one use and a short time.
- The clocks of proxy and game hosts must agree within seconds.
- For a few seconds after a game instance starts, logins to it fail, for longer from a proxy whose clock runs behind.

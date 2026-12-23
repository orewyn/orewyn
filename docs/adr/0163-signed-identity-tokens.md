# 0163. Signed identity tokens

Status: accepted

## Context

A proxy tells a game instance who a player is. The game instance must refuse an old, repeated or changed statement.

## Decision

- A token is opaque payload bytes with the issue time, a random 16-byte nonce and the name of the instance it is for, signed with the Ed25519 key of the proxy's certificate. The receiver verifies it with the certificate that the link showed, so there is no second key to hand out. The signed bytes start with `orewyn-token-v1`, apart from anything TLS signs.
- Only a peer with the proxy role can sign an accepted token.
- A token is accepted if it is at most 30 seconds old and at most 5 seconds ahead of the receiver's clock. The instance remembers the accepted ones for that time, in one memory for all links, of bounded size; a full memory refuses.
- A restart loses the memory, so a new instance refuses every token issued up to its start plus the allowed skew: the memory before the restart may have accepted any of those.
- The format byte versions the token.

A shared secret with HMAC would be shorter, but every game instance could then forge identities.

## Consequences

- Clocks must agree within a few seconds. A game instance takes no identity for the first 5 seconds after its start, and longer from a proxy whose clock runs behind.
- The proxy signs one token for each player and each game instance it sends the player to.

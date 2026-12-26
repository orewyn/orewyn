# ADR-0119. A proxy states who a player is in a signed token

## Context

A proxy tells a game instance who a player is, and the game instance must refuse an old, repeated or changed statement.

## Decision

- A token is opaque payload bytes with the issue time, a random 16-byte nonce and the name of the instance it is for, signed with the Ed25519 key of the proxy's certificate. The receiver verifies it with the certificate that the link showed. The signed bytes start with `orewyn-token-v1`, and the format byte versions the token.
- Only a peer with the proxy role can sign an accepted token.
- A token is accepted if it is at most 30 seconds old and at most 5 seconds ahead of the receiver's clock. The instance remembers accepted tokens for that time, in one bounded memory for all links; a full memory refuses.
- A restart loses the memory, so a new instance refuses every token issued up to its start plus the allowed skew.
- A shared HMAC secret is rejected: every game instance could then forge identities.

## Consequences

- Clocks must agree within a few seconds. A game instance takes no identity for the first 5 seconds after its start, and longer from a proxy whose clock runs behind.
- The proxy signs one token for each player and each game instance it sends the player to.

# ADR-0607. Close a connection over the limits of the game port at accept

## Context

Silent sockets on a full game port can use up the file descriptors, and one address must not keep every player out.

## Decision

- A connection over `max-connections` is closed at accept, with no message.
- A connection over `max-connections-per-address` takes no place of `max-connections`: it takes one of 16 places for refusals, where the client is told why, and is closed at once when none is free.
- The share counts an IPv6 `/64` as one address, as the other listeners do.
- Behind a load balancer the share is checked when the header has named the client; until then the connection takes a place of `max-connections`.

## Consequences

The sockets of the port are at most `max-connections` plus 16. A player who meets a full port sees a lost connection, not "The server is full of connections". One address can take all 16 refusal places, and then others over their share see no message either.

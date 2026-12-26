# ADR-0116. Security rules are one document, with limits on hostile clients

## Context

orewyn must be secure by default, and a hostile client or service must not exhaust an instance.

## Decision

1. `docs/design/security.md` holds the threat model, each rule with its check, the secure defaults and the defaults that are open on purpose. `SECURITY.md` says how to report a flaw.
2. **Packet budget in play**: a token bucket for each connection, `max-packets-per-second` (default 500) with a burst of 7 seconds. Over it, the edge disconnects with `disconnect.spam`. The budget is in front of the shared queues. The same client settings sent again are not passed to the kernel.
3. **One deadline before play**: `pre-play-timeout-ms` (default 60000) bounds the way from connect to play. Every path that does not reach play gives back the player's place.
4. **One connection for each player**: a new login ends the earlier one with `multiplayer.disconnect.duplicate_login`. The old connection reports no leave after it was replaced. A closed command queue ends the connection.
5. **Login budget for each address**: `max-logins-per-address-per-minute` (default 60), a token bucket checked before the key exchange. An IPv6 `/64` is one address. The table holds at most 16,384 addresses; when it is full, addresses with a full budget are forgotten, and if none is, a new address is not limited. Server list pings do not count.
6. **Claimed counts**: a decoder reserves at most 1,024 items; lists grow as items arrive.
7. **Session check**: `services-discovery-url` must be `https`, or `http` to a loopback address. A document read over `https` cannot name an `http` endpoint. At most 256 KiB are read.
8. **Limits cannot be configured away**: a wait or a rate of 0 is refused, and `pre-play-timeout-ms` is at least `login-timeout-ms`.
9. An external chunk file is read up to the chunk size limit.
10. **A frame limit for each state**, checked on the length prefix: 8 KiB in handshake, status and login, 64 KiB in configuration, 2 MiB in play.
11. **Guard rails**: `clippy::indexing_slicing` is denied in the protocol, net, edge, auth and config code, and `clippy::string_slice` in edge, auth and config. `clippy.toml` forbids unbounded Tokio channels and reading a `reqwest` body without a limit. Tests pin the security defaults and what a hostile client observes.

## Consequences

- The packet budget counts packets, not their cost.
- The login budget is for each address only; many addresses together are not limited.
- An instance behind a proxy that hides client addresses must raise `max-logins-per-address-per-minute` and `max-connections-per-address`.

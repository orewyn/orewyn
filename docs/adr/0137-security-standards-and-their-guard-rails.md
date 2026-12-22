# 0137. Security standards and their guard rails

Status: accepted

## Context

The owner asked on 2026-12-22 that what Loam builds is secure by default. Security rules were spread over [principles](../design/principles.md), [operations](../design/operations.md) and [edge](../design/edge.md), and the review itself was planned for 0.7.1, after most of the code. A review of the code as it is found these gaps:

- A client in play could send packets without limit. The queue of client actions and the queue of joins and leaves are shared by all players, so one client could make the kernel drop other players' actions, joins and leaves.
- Each step before play had a timeout, but not the whole way. A client that sent an ignored packet now and then stayed in configuration, with its connection and its player's place, for as long as it liked.
- A second login of one player left the first connection open. The kernel replaced the player, the first connection's command queue closed, and its task span on the closed queue. When it ended, its leave removed the second connection's player.
- A list decoder reserved room for the count that the peer claimed, up to the bytes left in the packet. An item is many times larger in memory than on the wire, so one packet could reserve a multiple of its size, once for each nested list.
- The session check read answers of any size, accepted a discovery URL on plain `http`, and followed a discovery document to any endpoint.
- A timeout of 0 was accepted; a keep-alive interval of 0 is a panic in the timer.
- A chunk's external `.mcc` file was read whole, whatever its size.

## Decision

1. **One document for the rules**: [docs/design/security.md](../design/security.md) holds the threat model, the rules with the check behind each, the secure defaults, the defaults that are open on purpose, and what each later milestone must keep. [SECURITY.md](../../SECURITY.md) says how to report a flaw. Every planned prompt applies the document; 0.7.1 stays the full review and no longer writes the first threat model.
2. **A packet budget in play**: a token bucket for each connection, `max-packets-per-second` (default 500) with a burst of 7 seconds, the values of Paper's packet limiter. Over it, the edge disconnects with `disconnect.spam`. The budget lives in the edge, in front of the shared queues. The same client settings sent again are not passed to the kernel.
3. **One deadline before play**: `pre-play-timeout-ms` (default 60000) bounds the way from connect to play. A guard (`LoginSlot`) ends the player's place on every path that does not reach play, also when the future is dropped.
4. **One connection for each player**: the edge keeps the connection of each player in play (`Sessions`). A new login ends the earlier connection with `multiplayer.disconnect.duplicate_login`, as vanilla does; the join of the new connection and the leave of the old one are ordered under one lock, and the old one reports no leave after it was replaced. A closed command queue ends the connection.
5. **Claimed counts**: `loam_protocol::codec::reserve_for` caps what a decoder reserves at 1,024 items; lists grow as items arrive.
6. **The session check stays on TLS and reads at most 256 KiB**: `services-discovery-url` must be `https`, or `http` to a loopback address for the test stub; a document read over `https` cannot name an `http` endpoint.
7. **Limits cannot be configured away**: a wait or a rate of 0 is refused; `pre-play-timeout-ms` is at least `login-timeout-ms`.
8. **An external chunk file is read up to the chunk size limit.**
9. **Guard rails**: `clippy::indexing_slicing` and `clippy::string_slice` are denied in `loam-edge`, `loam-auth` and `loam-config`, as they already were in `loam-protocol` and `loam-net`; `disallowed-methods` forbids `tokio::sync::mpsc::unbounded_channel` and reading a `reqwest` body without a limit; a test pins the security defaults; `crates/loam-server/tests/hostile.rs` holds what a hostile client observes.
10. `plugins.approve-all-permissions` stays `true` ([ADR 0063](0063-approve-all-permissions-by-default.md)): the owner asked for it. It is listed as a default that is open on purpose, and 0.7.1 changes it.

`ponytail:` the packet budget counts packets, not their cost. Upgrade path: a weight for each packet type when a costly one appears (chat, commands, creative item sets). `ponytail:` no limit on new connections for each address over time, so a client can still make the instance ask the session service often; the upgrade is a rate limit on logins for each address in `loam-net`'s listener, which belongs to 0.7.1 or earlier if a public instance runs before it.

## Consequences

- An admin sees two new keys in the generated config. A config with `services-discovery-url = "http://..."` to another machine no longer starts.
- A modified client that sends more than 500 packets a second for more than 7 seconds is disconnected. The swarm tests and the bench scenarios stay far below that.
- A player who logs in twice keeps the newer connection.
- New code in the five crates cannot index a slice without a check, and no crate can add an unbounded Tokio queue without a reasoned exception.
- Open findings in crates that other work owns at the moment (`loam-net` framing, `loam-kernel`, `loam-host`) are not in this change: a frame limit for each state before login, a share of the action queue for each player, a size and rate limit for plugin log lines, and permissions for the plugin cache directory.

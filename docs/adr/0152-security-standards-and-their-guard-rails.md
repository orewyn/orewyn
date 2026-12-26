# 0152. Security standards and their guard rails

Status: accepted

## Context

The owner asked on 2026-12-22 that what orewyn builds is secure by default. Security rules were spread over [principles](../design/principles.md), [operations](../design/operations.md) and [edge](../design/edge.md), and the review itself was planned for the security review milestone, after most of the code. A review of the code as it is found these gaps:

- A client in play could send packets without limit. The queue of client actions and the queue of joins and leaves are shared by all players, so one client could make the kernel drop other players' actions, joins and leaves.
- Each step before play had a timeout, but not the whole way. A client that sent an ignored packet now and then stayed in configuration, with its connection and its player's place, for as long as it liked.
- A second login of one player left the first connection open. The kernel replaced the player, the first connection's command queue closed, and its task span on the closed queue. When it ended, its leave removed the second connection's player.
- An address could log in as often as it liked, as long as it had at most 8 connections open at once. Each login costs a key exchange and a request to the session service, which limits how often one instance may ask.
- A list decoder reserved room for the count that the peer claimed, up to the bytes left in the packet. An item is many times larger in memory than on the wire, so one packet could reserve a multiple of its size, once for each nested list.
- The session check read answers of any size, accepted a discovery URL on plain `http`, and followed a discovery document to any endpoint.
- A timeout of 0 was accepted; a keep-alive interval of 0 is a panic in the timer.
- A chunk's external `.mcc` file was read whole, whatever its size.

## Decision

1. **One document for the rules**: [docs/design/security.md](../design/security.md) holds the threat model, the rules with the check behind each, the secure defaults, the defaults that are open on purpose, and what each later milestone must keep. [SECURITY.md](../../SECURITY.md) says how to report a flaw. Every planned prompt applies the document; the security review milestone stays the full review and no longer writes the first threat model.
2. **A packet budget in play**: a token bucket for each connection, `max-packets-per-second` (default 500) with a burst of 7 seconds, the values of Paper's packet limiter. Over it, the edge disconnects with `disconnect.spam`. The budget lives in the edge, in front of the shared queues. The same client settings sent again are not passed to the kernel.
3. **One deadline before play**: `pre-play-timeout-ms` (default 60000) bounds the way from connect to play. A guard (`LoginSlot`) ends the player's place on every path that does not reach play, also when the future is dropped.
4. **One connection for each player**: the edge keeps the connection of each player in play (`Sessions`). A new login ends the earlier connection with `multiplayer.disconnect.duplicate_login`, as vanilla does; the join of the new connection and the leave of the old one are ordered under one lock, and the old one reports no leave after it was replaced. A closed command queue ends the connection.
5. **A login budget for each address**: `max-logins-per-address-per-minute` (default 60), a token bucket that holds one minute of logins, checked in the edge before the key exchange. An IPv6 `/64` is one address. The table holds at most 16,384 addresses; when it is full, addresses with a full budget are forgotten, and if none is, a new address is not limited. Server list pings do not count. The swarm tests and the bench instances raise the key, because all their clients come from one address.
6. **Claimed counts**: `orewyn::protocol::codec::reserve_for` caps what a decoder reserves at 1,024 items; lists grow as items arrive.
7. **The session check stays on TLS and reads at most 256 KiB**: `services-discovery-url` must be `https`, or `http` to a loopback address for the test stub; a document read over `https` cannot name an `http` endpoint.
8. **Limits cannot be configured away**: a wait or a rate of 0 is refused; `pre-play-timeout-ms` is at least `login-timeout-ms`.
9. **An external chunk file is read up to the chunk size limit.**
10. **Guard rails**: `clippy::indexing_slicing` and `clippy::string_slice` are denied in `orewyn-edge`, `orewyn-auth` and `orewyn-config`, as they already were in `orewyn-protocol` and `orewyn-net`; `disallowed-methods` forbids `tokio::sync::mpsc::unbounded_channel` and reading a `reqwest` body without a limit; a test pins the security defaults; `crates/orewyn/tests/hostile.rs` holds what a hostile client observes.
11. `plugins.approve-all-permissions` stays `true` ([ADR 0063](0063-approve-all-permissions-by-default.md)): the owner asked for it. It is listed as a default that is open on purpose, and the security review milestone changes it.

`ponytail:` the packet budget counts packets, not their cost. Upgrade path: a weight for each packet type when a costly one appears (chat, commands, creative item sets). `ponytail:` the login budget is for each address only; many addresses together are not limited. Upgrade path: a budget for the whole instance on session service requests, with the cluster's proxy in the proxy milestone.

Added on 2026-12-22, when `Connection::set_frame_limit` reached `main`: **a frame limit for each state**. A frame's length is the client's claim, and the connection makes room for it. The edge accepts frames of at most 8 KiB in handshake, status and login, 64 KiB in configuration, and the protocol's 2 MiB only in play (`orewyn::edge::io::frame_limit`). A longer frame is refused by its length prefix, before its body arrives.

## Consequences

- An admin sees three new keys in the generated config. An instance behind a proxy that hides client addresses raises `max-logins-per-address-per-minute`, as it already raises `max-connections-per-address`. A config with `services-discovery-url = "http://..."` to another machine no longer starts.
- A modified client that sends more than 500 packets a second for more than 7 seconds is disconnected. The swarm tests and the bench scenarios stay far below that.
- A player who logs in twice keeps the newer connection.
- New code in the five crates cannot index a slice without a check, and no crate can add an unbounded Tokio queue without a reasoned exception.
- Open findings in crates that other work owns at the moment (`orewyn-net` framing, `orewyn-kernel`, `orewyn-host`) are not in this change: a share of the action queue for each player, a size and rate limit for plugin log lines, and permissions for the plugin cache directory.

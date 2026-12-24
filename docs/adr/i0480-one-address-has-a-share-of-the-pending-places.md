# i0480. One address has a share of the pending management places

Status: accepted

## Context

The management listener has 64 places for connections that have not shown the secret ([ADR 0697](0697-the-management-protocol.md)). One address could hold all of them with silent connections and keep every other client out, which breaks the rule of the [security design](../design/security.md) that a limit one peer reaches never costs another.

## Decision

One address holds at most 8 of the 64 places; an IPv6 `/64` counts as one address, as for logins. A connection over the share is closed. The count lives only while a place is held, so it has at most 64 entries. The share is fixed, not a config key: a panel needs one handshake at a time.

## Consequences

Filling the listener takes 8 addresses. Clients behind one reverse proxy or NAT share 8 pending handshakes; a ninth at the same moment is closed and has to connect again. Connected clients do not count.

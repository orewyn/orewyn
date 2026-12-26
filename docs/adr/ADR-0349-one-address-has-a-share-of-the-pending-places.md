# ADR-0349. One address has a share of the pending management places

## Context

The management listener has 64 places for connections that have not shown the secret ([ADR-0253](ADR-0253-the-management-protocol.md)). One address must not hold all of them and keep every other client out.

## Decision

One address holds at most 8 of the 64 places; an IPv6 `/64` counts as one address, as for logins. A connection over the share is closed. The count lives only while a place is held, so it has at most 64 entries. The share is fixed, not a config key.

## Consequences

Filling the listener takes 8 addresses. Clients behind one reverse proxy or NAT share 8 pending handshakes; a ninth at the same moment is closed. Connected clients do not count.

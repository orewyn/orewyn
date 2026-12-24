# i0668. One address has a share of the pending RCON places

Status: accepted

## Context

The RCON listener has 16 places for connections. One address could hold all of them with silent connections, open them again after the login timeout, and keep an admin out, which breaks the rule of the [security design](../design/security.md) that a limit one peer reaches never costs another.

## Decision

One address holds at most 4 of the 16 places before it has sent the password, counted as for the [management protocol](i0480-one-address-has-a-share-of-the-pending-places.md): an IPv6 `/64` is one address, and a connection over the share is closed. The place is given back when the login ends. The share is fixed, not a config key: a client sends its password at once.

## Consequences

Filling the listener with silent connections takes 4 addresses. Clients behind one SSH tunnel or proxy share the 4 pending places. Logged-in connections do not count against the share and still take one of the 16 places each.

# ADR-0405. One address has a share of the pending RCON places

## Context

The RCON listener has 16 places. One address could hold all of them with silent connections and keep an admin out, but a limit one peer reaches must never cost another.

## Decision

One address holds at most 4 of the 16 places before it has sent the password, counted as for the management protocol ([ADR-0349](ADR-0349-one-address-has-a-share-of-the-pending-places.md)): an IPv6 `/64` is one address, and a connection over the share is closed. The place is given back when the login ends. The share is fixed, not a config key.

## Consequences

- Filling the listener with silent connections takes 4 addresses.
- Clients behind one SSH tunnel or proxy share the 4 pending places. Logged-in connections do not count against the share and still take one of the 16 places each.

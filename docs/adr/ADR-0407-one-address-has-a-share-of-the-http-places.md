# ADR-0407. One address has a share of the HTTP places

## Context

The HTTP listener of the plugins ([ADR-0232](ADR-0232-plugins-serve-http-through-the-instance.md)) has 64 places and no password. One address could hold all of them with slow requests, and a reverse proxy has one address for all its clients.

## Decision

- One address holds at most 16 of the 64 places; an IPv6 `/64` counts as one address, as for logins. A connection over the share is closed.
- The share is the config key `http.max-connections-per-address`, because the admin of a reverse proxy must be able to raise it.
- The share also applies to loopback addresses: a local process is not trusted to take every place.

## Consequences

- Filling the listener takes 4 addresses.
- A reverse proxy that is not configured for it has 16 requests at once; the admin raises the share to 64 and limits each client in the proxy.

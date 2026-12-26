# i0671. One address has a share of the HTTP places

Status: accepted

## Context

The HTTP listener of the plugins has 64 places and checks no password ([ADR 0650](0650-plugins-serve-http-through-the-instance.md)). One address could hold all of them with slow requests and keep every other client out. A reverse proxy in front of the listener has one address for all its clients.

## Decision

One address holds at most 16 of the 64 places; an IPv6 `/64` counts as one address, as for logins. A connection over the share is closed. The share is the config key `http.max-connections-per-address`, unlike the fixed shares of the [metrics](i0670-one-address-has-a-share-of-the-metrics-places.md) and RCON listeners, because the admin of a reverse proxy must be able to raise it.

The share also applies to loopback addresses: a local process is not trusted to take every place.

## Consequences

Filling the listener takes 4 addresses. A reverse proxy that is not configured for it has 16 requests at once; the admin raises the share to 64 and limits each client in the proxy.

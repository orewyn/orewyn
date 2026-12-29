# ADR-2843. Mojang compares the address of a login

## Context

Vanilla's `prevent-proxy-connections` refuses a player who joined Mojang from another address than the one the server sees. The server never learns Mojang's address: authlib sends the player's address as `ip` to the session check, which then finds nobody.

## Decision

The key `prevent-proxy-connections`, off by default, makes the session check send `ip`, written as Java writes it. The address is the one limits and bans use, so behind `proxy-protocol-trusted` it is the one in the header.

## Consequences

Mojang decides what counts as the same address. A refused player reads vanilla's "unverified username" reason, as on a vanilla server. Players behind a VPN, or who reach Mojang over IPv4 and the instance over IPv6 or a LAN, are refused. With Velocity forwarding there is no session check, so the key does nothing.

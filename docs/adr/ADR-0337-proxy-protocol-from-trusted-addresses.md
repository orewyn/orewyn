# ADR-0337. The PROXY protocol is read from trusted addresses only

## Context

Behind a TCP load balancer every connection has the balancer's address. The PROXY protocol names the client, but anyone who can send it can name any address.

## Decision

- `proxy-protocol-trusted` lists the addresses and networks of the balancers; empty, the default, is off. When it is set, the game port takes connections only from them, and each starts with a version 1 or 2 header; anything else is closed without an answer. No mode accepts both kinds, because it would let a client that reaches the port choose its address.
- A header that names no client (`UNKNOWN`, `LOCAL`, an unspecified family), as a health check sends, keeps the balancer's address.
- The header is read in the connection's own task, never in the accept loop, within `login-timeout-ms`. The connection counts in `max-connections` from the accept, and in `max-connections-per-address` once its address is known.
- The reader takes exactly the header's bytes, and at most 2 KiB after the fixed part of version 2. Extensions of version 2, the checksum among them, are skipped.

## Consequences

With it on, nobody can connect to the game port directly. The other ports (RCON, management, metrics, HTTP, Query) take no header.

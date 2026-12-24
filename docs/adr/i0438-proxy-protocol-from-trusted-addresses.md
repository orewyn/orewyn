# i0438. The PROXY protocol from trusted addresses only

Status: accepted

## Context

Behind a TCP load balancer every connection has the balancer's address, so the limits for each address and `ban-ip` hit everyone. The PROXY protocol names the client at the start of a connection, but anyone who can send it can name any address.

## Decision

One key, `proxy-protocol-trusted`, lists the addresses and networks of the balancers; empty, the default, is off. When it is set, the game port takes connections only from them, and each starts with a version 1 or 2 header; anything else is closed without an answer. There is no mode that accepts both kinds: it would let a client that reaches the port choose its address. A header that names no client (`UNKNOWN`, `LOCAL`, an unspecified family), as a balancer's health check sends, keeps the balancer's address.

The header is read in the connection's own task, never in the accept loop, within `login-timeout-ms`. The connection counts in `max-connections` from the accept, and in `max-connections-per-address` once its address is known. The reader takes exactly the header's bytes, and at most 2 KiB after the fixed part of version 2. Extensions of version 2, the checksum among them, are skipped.

## Consequences

An admin who turns it on can no longer connect to the game port directly. The other ports (RCON, management, metrics, HTTP, Query) take no header.

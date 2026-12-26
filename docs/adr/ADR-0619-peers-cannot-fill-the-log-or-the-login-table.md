# ADR-0619. Peers cannot fill the log or the login table

## Context

Anyone who reaches the port could write a log line for each connection or queued request, without limit. Once the table of the [login limit](ADR-0116-security-standards-and-their-guard-rails.md) was full, every new address logged in without a limit.

## Decision

- A connection that fails before login is logged at `debug`. After login, it stays `info`.
- A refused login (ban, whitelist, a plugin, a full queue) stays `info`, and a failed session check `warn`: each one costs a login of the budget of its address.
- A line about a full status or login queue, or a login that did not come through the proxy, is written at most once in 10 seconds.
- While the table is full, the addresses that it cannot hold share one login budget, as large as that of one address.

## Consequences

To see why a client cannot connect, an admin turns the edge log to `debug`. A wrong forwarding secret shows one line in 10 seconds, not one for each player. Someone who holds 16,384 addresses or IPv6 `/64`s at once can use up the shared budget, so that new addresses wait; addresses in the table keep their own.

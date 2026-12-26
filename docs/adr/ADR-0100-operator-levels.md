# ADR-0100. Operators are kept in `ops.json`

## Context

Plugins and commands must ask who is an operator, and server owners already have vanilla's file.

## Decision

- The config key `ops-file` (default `ops.json`) names a file in vanilla's format, with levels 0 to 4. It is read at start and written by `op`, `deop` and the management protocol.
- A missing file means that nobody is an operator. A bad file or a level above 4 stops the start.
- A player is matched by UUID. The edge puts the level on the connection information at login, so it is part of the recorded input and a replay needs no file ([ADR-0052](ADR-0052-the-replay-boundary-at-the-kernels-input.md)).
- `host:clients/read` has `operator-level(player)`: 0 to 4.

## Consequences

A hand edit of the file needs a restart.

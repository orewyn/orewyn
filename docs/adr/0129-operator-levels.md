# 0129. Operator levels from ops.json

Status: accepted

## Context

The anti-cheat sends alerts to staff, so a plugin must ask who is an operator ([milestone 0.0.12](../milestones/0.0.12.md)). Commands and `op` come in 0.2.4. Vanilla keeps operators in `ops.json`.

## Decision

- The config key `ops-file` (default `ops.json`) names a file in vanilla's format. The instance reads it once at start. A missing file means no operators; a bad file or a level outside 1 to 4 stops the start.
- A player is matched by UUID. The edge puts the level on the connection information at login, so it is part of the recorded input and a replay needs no file ([ADR 0059](0059-the-replay-boundary-at-the-kernels-input.md)).
- `host:clients/read` gains `operator-level(player)`: 1 to 4, or 0.

## Consequences

- A server owner copies their `ops.json` over.
- A change of the file needs a restart. `ponytail:` 0.2.4's `op` and `deop` commands change the running list and write the file.

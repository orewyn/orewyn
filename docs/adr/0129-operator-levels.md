# 0129. Operator levels from ops.json

Status: accepted

## Context

A plugin sends alerts to staff, so a plugin must ask who is an operator ([client events milestone](../milestones/client-events.md)). Commands and `op` come in the chat and commands milestone. Vanilla keeps operators in `ops.json`.

## Decision

- The config key `ops-file` (default `ops.json`) names a file in vanilla's format. The instance reads it once at start. A missing file means no operators; a bad file or a level outside 1 to 4 stops the start.
- A player is matched by UUID. The edge puts the level on the connection information at login, so it is part of the recorded input and a replay needs no file ([ADR 0059](0059-the-replay-boundary-at-the-kernels-input.md)).
- `host:clients/read` gains `operator-level(player)`: 1 to 4, or 0.

## Consequences

- A server owner copies their `ops.json` over.
- A change of the file needs a restart. `ponytail:` the `op` and `deop` commands of the chat and commands milestone change the running list and write the file.

# ADR-0531. A replay recording is a new file for the instance user only

## Context

A recording holds player addresses and console, RCON and chat lines.

## Decision

On Unix, a start removes an earlier recording at `replay.path` and creates a new file with mode 0600, as for crash reports. It does not follow a link or write to a special file at that path: the start fails.

## Consequences

A tool that runs as another user cannot read recordings. An admin who linked `replay.path` elsewhere sets `replay.path` to the target. Windows is not covered: a file takes the access list of its folder.

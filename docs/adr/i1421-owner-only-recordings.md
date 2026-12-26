# i1421. A replay recording is a new file for the instance user only

Status: accepted

## Context

A recording holds player addresses and console, RCON and chat lines. It was created with `File::create`, so with the usual umask 022 every local user read it. A start reuses `replay.path`, and truncating a file keeps its mode.

## Decision

On Unix, a start removes an earlier recording at `replay.path` and creates a new file with mode 0600, as for crash reports. It does not follow a link or write to a special file at that path: the start fails.

## Consequences

A recording from an earlier version is protected from the next start. A tool that runs as another user can no longer read recordings. An admin who linked `replay.path` elsewhere sets `replay.path` to the target instead. Windows is not covered: a file takes the access list of its folder.

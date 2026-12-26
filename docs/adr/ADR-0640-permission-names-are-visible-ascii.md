# ADR-0640. Permission names are visible ASCII

## Context

A plugin author chooses the names under `permissions.request`, `permissions.cluster-services` and `named-permissions`. The reason that a plugin stays off repeats them to the admin's terminal and log. A control, bidirectional or zero-width character in one can add a false line, send an escape sequence or make two names look alike.

## Decision

Each of these names holds only visible ASCII characters (`!` to `~`). A manifest with another is refused when it is parsed, before any check that repeats a name, and the refusal escapes the name.

## Consequences

A named permission cannot be written in another script. A list of invisible Unicode characters to refuse would need upkeep and would still miss some.

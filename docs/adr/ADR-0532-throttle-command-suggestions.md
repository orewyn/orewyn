# ADR-0532. Requests for completions are throttled apart from chat

## Context

`command_suggestion` needs throttling, but a vanilla client sends it with each key typed in an argument that the instance completes, so the numbers of chat would disconnect a typing player.

## Decision

- A line to complete passes the check for illegal characters, as chat does ([ADR-0155](ADR-0155-unsigned-chat.md)).
- The spam counter of chat counts it with its own count: 1 for each request, falling by 1 a tick, disconnect with `disconnect.spam` at 500. Operators are exempt.
- The kernel keeps the command table of each operator level and drops them when the plugins' commands are published.

## Consequences

A new source of commands must be published through the same step, or the tables are stale.

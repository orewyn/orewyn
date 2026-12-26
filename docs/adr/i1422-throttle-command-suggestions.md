# i1422. Requests for completions are throttled apart from chat

Status: accepted

## Context

A `command_suggestion` packet reached the kernel without the checks of chat ([ADR 0204](0204-unsigned-chat.md)), so one player could make the kernel complete as many lines as the packet budget allowed. A vanilla client sends this packet with each key typed in an argument that the instance completes. With the numbers of chat (20 for each message, disconnect at 200) a player who types a name would be disconnected.

## Decision

- A line to complete passes the check for illegal characters, as chat does.
- It is counted by the spam counter of chat with its own count: 1 for each request, falling by 1 a tick, disconnect with `disconnect.spam` at 500. Operators are exempt.
- The kernel keeps the command table of each operator level and drops them when the plugins' commands are published.

## Consequences

- Typing under 20 keys a second never disconnects. A flood gets 500 requests, then 20 a second.
- A new source of commands must be published through the same step, or the tables are stale.

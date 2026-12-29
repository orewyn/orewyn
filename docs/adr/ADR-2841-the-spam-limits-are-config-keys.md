# ADR-2841. The spam limits of chat and commands are config keys

## Context

The limits of [ADR-0155](ADR-0155-unsigned-chat.md) were constants. An admin of a vanilla server sets them with `chat-spam-threshold-seconds` and `command-spam-threshold-seconds`.

## Decision

- Two config keys of the same names set the limits, 10 by default, and `orewyn import` carries both.
- As in vanilla, a message adds 20 to its count, the count falls by 1 a tick, and a player who is not an operator is disconnected when it reaches 20 times the key.
- `0` is no limit. The import writes a negative value of vanilla as `0`.
- The limit of completion requests ([ADR-0532](ADR-0532-throttle-command-suggestions.md)) has no key.

## Consequences

With `0`, only `max-packets-per-second` bounds how fast a player chats and runs commands. The keys of a proxy hold for its players, as the proxy screens what they type. A change takes a restart.

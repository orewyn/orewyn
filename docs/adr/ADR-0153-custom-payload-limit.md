# ADR-0153. A plugin sends custom payloads of at most 32767 bytes

## Context

Plugins send payloads to clients as well as receive them ([ADR-0098](ADR-0098-interaction-and-payload-events.md)). Vanilla accepts 1048576 bytes from a server and sends at most 32767 to it.

## Decision

- `send-payload` of `host:clients/manage` takes a player, a `namespace:path` channel and bytes. `ctx.send_payload` is the SDK call.
- The limit is 32767 bytes, the same in both directions. A longer payload and a channel that is not `namespace:path` are refused with the reason, and nothing is sent.

## Consequences

A plugin that needs more splits its data. The limit can be raised to vanilla's without breaking a plugin.

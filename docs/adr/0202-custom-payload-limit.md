# 0202. A plugin sends custom payloads of at most 32767 bytes

Status: accepted

## Context

[ADR 0127](0127-interaction-and-payload-events.md) gave plugins the payloads that clients send. The [movement milestone](../milestones/movement.md) asks for the other direction with a size limit. Vanilla accepts 1048576 bytes from a server and sends at most 32767 to it.

## Decision

- `send-payload` of `host:clients/manage` takes a player, a `namespace:path` channel and bytes. `ctx.send_payload` is the SDK call.
- The limit is 32767 bytes, the same in both directions. A longer payload and a channel that is not `namespace:path` are refused with the reason, and nothing is sent.

## Consequences

A plugin that needs more splits its data. The limit can be raised to vanilla's without breaking a plugin.

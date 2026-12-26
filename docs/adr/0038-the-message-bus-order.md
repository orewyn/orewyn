# 0038. The message bus: next tick, a fixed order

Status: accepted

## Context

Copies of one plugin share no memory. Scopes need a way to talk that gives the same result whatever the order in which the copies run, so that the parallel regions milestone can run them in parallel.

## Decision

- `host:bus/send` sends bytes to the copy of the same plugin in a world, by world handle. The permission is `host:bus/send`. At instance scope the call returns an error.
- A message sent in tick N reaches the copy at the start of its call in tick N+1, in `tick-input.messages`, before its other work. The host sorts all messages of a tick by plugin, destination world, source world, then the sender's sequence number (a counter for each plugin and source world). The order does not depend on the order of the senders.
- A message to a world with no copy is dropped and logged. So is a message to a world that unloads before delivery.
- Limits, with the config keys under `[plugin-limits]`: `bus-payload-bytes` (64 KiB) and `bus-messages-per-tick` (1,024 for each copy). Over a limit, `send` returns an error and nothing is delivered.
- `ponytail:` the receive is part of `tick-input`, not a separate `receive` export. A separate export needs optional exports in the component world, which the Wasmtime bindings do not give. Upgrade path: the SDK of the Rust SDK milestone can hide the difference.

## Consequences

The sorted delivery is a pure function with a property test. A copy that sends and receives in one tick sees its own message only in the next.

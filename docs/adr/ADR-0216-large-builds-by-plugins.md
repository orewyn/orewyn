# ADR-0216. Large builds by plugins

## Context

A tick takes 32768 blocks of a plugin, so a large shape does not fit in one call, and a plugin with no queries or messages is not called every tick.

## Decision

- `host:blocks/write` has `set-block-entities`, in the form that `read.block-entities` answers: each compound names its type in `id`. The host checks each compound and drops its position keys. At most 4 MiB a plugin and tick. Entities are set after the blocks of earlier calls, and left out where the position is air or not loaded. Clients that have the chunk are sent the new data.
- `host:blocks/write.wake` asks for one empty message from `host:blocks/write` in the next tick.
- The SDK splits: `ctx.build` and `ctx.fill` write 16384 blocks a tick, half of the limit, so that the plugin's own writes still fit. `ctx.build` then writes the block entities. Builds queue behind each other.

A queue in the host is rejected: it would hold a plugin's blocks without a bound and outlive its copy. A higher limit for each call is rejected: it moves the cost into one tick.

## Consequences

A large build appears over several ticks and a client can see it grow. A reload or a trap forgets what the SDK still holds. A block in a chunk that is not loaded is left out, as with `set`, except in a copy of a template.

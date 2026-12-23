# 0560. Large builds by plugins

Status: accepted

## Context

A tick takes 32768 blocks of a plugin, so a schematic or a large shape did not fit in one call, and writes carried no block entities: a pasted chest was empty. A plugin without queries or messages is not called every tick, so the SDK cannot go on with a build on its own.

## Decision

- `host:blocks/write` gains `set-block-entities`, in the form that `read.block-entities` answers: each compound names its type in `id`. The host checks each compound and drops its position keys. At most 4 MiB a plugin and tick. Entities are set after the blocks of earlier calls, and left out where the position is air or not loaded. Clients that have the chunk are sent the new data.
- `host:blocks/write.wake` asks for one empty message from `host:blocks/write` in the next tick.
- The SDK splits: `ctx.build` writes 16384 blocks a tick, half of the limit, so that the plugin's own writes still fit, then the block entities. `ctx.fill` takes the positions of a satchel shape or of block text, `ctx.paste` a satchel schematic. Builds queue behind each other.

Rejected: a queue in the host, which would hold a plugin's blocks in the instance's memory without a bound and outlive its copy. Rejected: a higher limit for each call, which moves the cost into one tick.

## Consequences

A large build appears over several ticks and a client can see it grow. A reload or a trap forgets what the SDK still holds. A block in a chunk that is not loaded is left out, as with `set`, except in a copy of a template. Block entities of a schematic saved by an old version are not upgraded.

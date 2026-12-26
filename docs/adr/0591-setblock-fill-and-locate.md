# 0591. `setblock`, `fill` and `locate` are built in

Status: accepted

## Context

The three commands of the [chat and commands milestone](../milestones/chat-and-commands.md) act on blocks and on the generator. [ADR 0206](0206-one-command-registry.md) keeps vanilla commands in the kernel.

## Decision

- `setblock` and `fill` write through the same editor as players and plugins, in vanilla's order: every block first, then the neighbours are told. The limit is the default of `max_block_modifications`, 32768.
- They send no plugin event, as `write_blocks` of a plugin sends none: the sender is an operator.
- `locate` asks the generator (`WorldGenerator::find`). A player's search runs on a thread of its own, one at a time, so the tick goes on; standard input and RCON get the answer at once, because they wait for it, so their search runs on the tick thread.
- The command tree names vanilla's parsers (`block_pos`, `block_state`, `block_predicate`, `resource_or_tag`), so a client completes and marks them as on a vanilla server.

## Consequences

A search of the console can stall a tick. Plugin generators cannot be searched until the WIT contract carries the search.

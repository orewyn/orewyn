# ADR-0222. `setblock`, `fill` and `locate` are built in

## Context

These commands act on blocks and on the generator, and vanilla commands stay in the kernel ([ADR-0157](ADR-0157-one-command-registry.md)).

## Decision

- `setblock` and `fill` write through the same editor as players and plugins, in vanilla's order: every block first, then the neighbours are told. The limit is the default of `max_block_modifications`, 32768.
- They send no plugin event, as `write_blocks` of a plugin sends none: the sender is an operator.
- `locate` asks the generator (`WorldGenerator::find`). A player's search runs on a thread of its own, one at a time, so the tick goes on. Standard input and RCON wait for the answer, so their search runs on the tick thread.
- The command tree names vanilla's parsers (`block_pos`, `block_state`, `block_predicate`, `resource_or_tag`), so a client completes and marks them.

## Consequences

A search from the console can stall a tick.

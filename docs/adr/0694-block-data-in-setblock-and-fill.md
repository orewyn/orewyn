# 0694. Block data in `setblock` and `fill`

Status: accepted

## Context

The [chat and commands milestone](../milestones/chat-and-commands.md) asks for the `{...}` data of a block in [`setblock` and `fill`](0591-setblock-fill-and-locate.md). The data is NBT written as text, and it comes from the sender of the command.

## Decision

- The reader of NBT text is `orewyn::protocol::snbt`, shared with the block predicates of item components. It stops at vanilla's depth of 512.
- The kernel knows no NBT. `ContainerFormat` of `orewyn-model` reads the text and builds the block entity. The block entity type of each block comes from `reports/block_entities.json`.
- As in vanilla, the data replaces what the block entity held, a block without a block entity ignores it, and a filter of `fill` matches a part of the data.
- A tag has the memory budget of NBT from the network, 2 MiB. One `fill` writes at most 32 MiB of block data, which vanilla does not limit.

The [questions of the security standards](../design/security.md#before-you-merge-a-change):

1. The largest input is a command line: 32767 characters from a client. A longer line from the console is refused over 2 MiB of text before it is parsed, and the parsed tag is held to the network budget. The text of one `fill` is copied into at most `max_block_modifications` blocks, checked against 32 MiB before any is written.
2. Only an operator (level 2) can send it. The work runs on the tick thread, as every command does, and is bounded by the limits above.
3. No new wait.
4. The reader has a property test and the fuzz target `snbt`.
5. No config key.
6. No new log line.

## Consequences

The data of a loot table or a spawner is stored as written and is not checked against the block entity's type. A running furnace is compared by a filter with what its chunk last stored.

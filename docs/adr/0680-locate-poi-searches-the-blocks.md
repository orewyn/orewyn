# 0680. `locate poi` searches the blocks, and saves keep every point of interest

Status: accepted

## Context

`locate poi` is the last `locate` of the [chat and commands milestone](../milestones/chat-and-commands.md). Vanilla answers it from an index that it keeps for every chunk, the `poi/` files. orewyn wrote only Nether portals into them ([ADR 0622](0622-portals-travel-in-the-kernel.md)) and keeps no index in memory.

## Decision

- Which block states are a point of interest, and the three tags of the types, are a table in `orewyn-world`. A test compares the tags with vanilla's data, and the recorded answers cover each type.
- A search looks at the blocks of the chunks in memory and asks storage for the others (`WorldStorage::points_of_interest`, which replaces `portals`). Portals use the same search.
- `vanilla:anvil` writes every point of a chunk that it saves, not only portals. A point that stays keeps its claims, and a record of a type that orewyn does not know stays.
- `cargo xtask locate-record` builds the blocks of `crates/orewyn/tests/locate/cases.json` in the vanilla server and records its answers, which the integration test compares with orewyn's.

This replaces the two points of ADR 0622 about portals being the only points that orewyn writes.

## Consequences

- Vanilla finds the beds and job sites of a save of orewyn, without scanning the blocks.
- A chunk saved by an older orewyn has only portals in its index until it is saved again.
- The blocks in memory are looked at on the tick thread. A chunk section whose palette holds no point costs no look at its blocks.
- The six questions of the [security standards](../design/security.md): no new packet, listener, queue, host import, file reader or config key. The command needs operator level 2, looks at a fixed radius, and one search of a player runs at a time.

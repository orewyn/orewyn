# 0622. Portals travel in the kernel, between the worlds of one save

Status: accepted

## Context

A portal joins two worlds. A block behaviour provider sees one world, and the chunks on the other side are not loaded when a player arrives there. Worlds are named freely in the config, so something must say which of them belong together. Vanilla keeps the positions of Nether portals in the `poi/` files, and the search for the way back reads them.

## Decision

- The kernel travels: it counts the ticks of a player in a portal, holds the chunks of the destination as if a player stood there, and searches or builds the portal once they are full. Fire that lights a frame is handled where blocks are written, so players, plugins and ticks light portals the same way.
- The frame rule is in `orewyn-world`, shared with `vanilla:blocks`, which breaks a portal whose frame is broken and fills end portal frames.
- Worlds with the same `storage` and `path` are linked: they are the dimensions of one vanilla save.
- The portal index is vanilla's POI files. `vanilla:anvil` writes the Nether portal points of each chunk that it saves and answers `WorldStorage::portals` from them; other points stay as they are (since [ADR 0680](0680-locate-poi-searches-the-blocks.md) it writes every point). A storage with no index answers by loading the chunks.
- `host:worlds/manage` gains `move-player-to`, a move with an arrival position.

## Consequences

- A save from vanilla works without configuration, and vanilla finds the same portals in a save of orewyn.
- Worlds with no storage, or in different folders, are linked by the `nether` and `end` keys of the overworld, which win over the shared folder. The way back is the same link reversed, so two overworlds cannot name one world.
- A traveller waits in the source world while the destination loads, at most 1200 ticks.
- The six questions of the [security standards](../design/security.md): no new packet, listener or queue. The two new config keys name configured worlds, and a start refuses any other value. The new host call takes a player and a world handle and a position of finite numbers, and needs the permission that `move-player` needs. POI files are read by the reader that exists. A player starts a travel only by standing in a portal; there is at most one for each player, and it loads no more chunks than a player does. A search looks at a fixed radius.

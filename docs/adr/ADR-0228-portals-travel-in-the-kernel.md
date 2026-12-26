# ADR-0228. Portals travel in the kernel, between the worlds of one save

## Context

A portal joins two worlds, a block behaviour provider sees only one, and the chunks on the other side are not loaded when a player arrives.

## Decision

- The kernel travels: it counts the ticks of a player in a portal, holds the chunks of the destination as if a player stood there, and searches or builds the portal once they are full. Fire that lights a frame is handled where blocks are written, so players, plugins and ticks light portals the same way.
- The frame rule is shared with `vanilla:blocks`, which breaks a portal whose frame is broken and fills end portal frames.
- Worlds with the same `storage` and `path` are linked: they are the dimensions of one vanilla save. Other worlds are linked by the `nether` and `end` keys of the overworld, which win over the shared folder. The way back is the same link reversed, so two overworlds cannot name one world.
- The portal index is vanilla's POI files ([ADR-0245](ADR-0245-locate-poi-searches-the-blocks.md)). A storage with no index answers by loading the chunks.
- `host:worlds/manage` has `move-player-to`, a move with an arrival position. It needs the permission that `move-player` needs.

## Consequences

- A save from vanilla works without configuration, and vanilla finds the same portals in a save of orewyn.
- A traveller waits in the source world while the destination loads, at most 1200 ticks.
- A player starts a travel only by standing in a portal, at most one for each player, and it loads no more chunks than a player does.

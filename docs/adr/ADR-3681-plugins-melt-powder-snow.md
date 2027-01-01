# ADR-3681. Plugins melt the powder snow that something burning is in

## Context

In vanilla, powder snow puts out a burning player, mob or arrow, and the snow is gone. [ADR-3375](ADR-3375-fallow-owns-vanilla-behaviour-and-orewyn-owns-what-enables-it.md) gives what a projectile does to a block to Fallow and does not name what a burning body does to one. [ADR-0493](ADR-0493-mobs-share-the-exposure-of-players.md) lets the surroundings harm mobs by the code of players.

## Decision

- What the surroundings do to a body is the core's: it burns, powder snow puts it out and freezes it, and a berry bush scratches it, for players and mobs alike.
- What a burning body or arrow does to the powder snow is a plugin's. Fallow melts it.
- The core tells the plugin that claims the block which burning body the snow put out, and whether that body may change blocks. While a plugin claims the block, the core melts nothing.
- The native code that melts the snow under players and arrows stays, with fixes for its bugs, until Fallow runs the same. It is not extended to mobs.

## Consequences

- Until Fallow melts the snow, a burning mob goes out in powder snow and leaves it there.
- Once the native code has left, powder snow on an instance without plugins puts out what burns and stays.

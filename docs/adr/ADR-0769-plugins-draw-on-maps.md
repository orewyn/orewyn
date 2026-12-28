# ADR-0769. Plugins draw on maps

## Context

The instance keeps maps and sends them to their holders, and draws nothing ([ADR-0687](ADR-0687-the-core-keeps-and-shows-maps.md)). A plugin makes maps ([ADR-0764](ADR-0764-a-plugin-makes-the-new-map.md)) and needs to draw on them: the land for survival, pictures and menus for a minigame, sometimes different for each player.

## Decision

- `host:maps/write` draws a rectangle of map colours into the saved drawing of an unlocked map, or over it for one player. The drawing of one player is kept in memory, by plugin, and colour 0 shows what is below.
- It puts cursors on a map for everyone or for one player. Each plugin replaces only its own. Cursors are not saved. A cursor's name is plain text.
- It turns a map's marking of players and frames on and off, and reads the world, middle, scale, lock and marking of a map.
- Holders are sent only the pixels that changed.
- Text, pictures and pictures across several maps are drawn in the guest by `orewyn::maps::MapCanvas`, which holds the map palette and a font. The host takes pixels only.

## Consequences

Cursors and drawings for one player end when the player leaves or the plugin is removed, and the plugin puts them again. A hot reload keeps them. A drawing for one player takes 16 KiB a map and plugin, so a player has at most 64. The palette is a copy of vanilla's colour table in the SDK and changes with it. A styled cursor name is not possible.

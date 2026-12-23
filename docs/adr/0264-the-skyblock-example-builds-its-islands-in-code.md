# 0264. The SkyBlock example builds its islands in code

Status: accepted

## Context

An example generator should recreate the SkyBlock 2.1 map of Noobcrew. The map is another author's work, and its downloads were withdrawn in 2026. orewyn has no container that a player can open, and sends no block entities to clients.

## Decision

- `example:skyblock` draws the islands layer by layer in code, after the blueprints of the Minecraft Wiki. No file of the map is downloaded or bundled.
- The chests carry their items as block entity NBT, which `vanilla:anvil` saves in vanilla's format. The plugin writes that NBT itself, since only a chest needs it.
- The Nether island is made in a dimension without sky light, so the generator offers the overworld and the Nether only.
- The sand island stands 64 blocks west: the blueprints give no distance.

## Consequences

- Players in orewyn cannot take from the chests until orewyn has containers. The plugin then needs no change.
- A second plugin that writes NBT should move the writer into `orewyn::kit`.

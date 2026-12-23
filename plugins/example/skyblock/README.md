# SkyBlock

A world generator with the starting islands of Noobcrew's SkyBlock 2.1 map in an empty world. It
holds the layout and the chest contents as code, after the
[blueprints of the Minecraft Wiki](https://minecraft.wiki/w/Skyblock/Blueprints), and uses no
file of the original map.

| Plugin ID | Permission |
|---|---|
| `example:skyblock` | `host:blocks/read` |

## Install

From the repository root:

```sh
cargo xtask plugins
cp plugins/target/packages/orewyn_example_skyblock.wasm /path/to/instance/plugins/
```

## Configure

An overworld and a Nether, both saved to disk:

```toml
[worlds]
default = "orewyn:world"

[worlds."orewyn:world"]
generator = "example:skyblock"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
physics   = "vanilla:physics"
path      = "worlds/skyblock"
spawn     = [0.5, 64.0, 0.5]
game-mode = "survival"

[worlds."orewyn:world_nether"]
type      = "minecraft:the_nether"
generator = "example:skyblock"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
physics   = "vanilla:physics"
path      = "worlds/skyblock"
spawn     = [0.5, 64.0, 0.5]

# Only needed with `approve-all-permissions = false`.
[plugins."example:skyblock"]
permissions = { approved = ["host:blocks/read"] }
```

The plugin has no settings.

## What you get

| World | Island | Chest |
|---|---|---|
| Overworld | The L-shaped island with the oak tree, over one bedrock block | Lava bucket, ice |
| Overworld | The sand island with a cactus, 64 blocks west | 10 obsidian, melon slice, pumpkin seeds |
| Nether | The glowstone island with a lit portal and two mushrooms | Birch sapling, sugar cane, ice |

- The blueprints give the shapes, not the positions: where the islands stand, including the 64
  blocks to the sand island, is this plugin's choice.
- Portals do nothing yet. A plugin moves a player to the Nether world with `host:worlds/manage`.
- The End is not supported: a world of that type stops the start.

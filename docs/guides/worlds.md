# Worlds

An instance runs one or more worlds. A world has a name, a spawn point and its players. With no `[worlds."..."]` table the instance has the default world `loam:world`: the vanilla overworld (`vanilla:overworld`), saved as Anvil in `worlds/world` (`vanilla:anvil`) and lit as vanilla lights it (`vanilla:lighting`). A table that you write keeps exactly the keys that you write, so an empty table is a void world.

## Configure worlds

```toml
[worlds]
default = "loam:lobby"   # players join this world
max = 64                 # most worlds, persistent and temporary

[worlds."loam:lobby"]
spawn = [0.5, 64.0, 0.5]

[worlds."loam:arena"]
spawn = [0.5, 100.0, 0.5]
```

- The keys of a world, all optional:

  | Key | Meaning |
  |---|---|
  | `type` | The dimension type: `minecraft:overworld` (default), `minecraft:the_nether` or `minecraft:the_end`. |
  | `seed` | An integer, or text that is hashed as vanilla does. Empty picks a random seed that storage keeps. A seed that storage holds wins over the config. |
  | `generator` | A plugin ID that provides `loam:world-gen/api`. Empty: a void world. |
  | `storage` | A plugin ID that provides `loam:world-storage/api`. Empty: chunks stay in memory. Needs `path`. |
  | `structures` | Whether `vanilla:overworld` places structures, as vanilla's `generate-structures`. Default `true`. Today they shape the terrain and are saved as chunk data; their blocks are not placed yet. |
  | `lighting` | A plugin ID that provides `loam:lighting/api`. Empty: full sky light, no block light. |
  | `physics` | A plugin ID that provides `loam:physics/api`, normally `vanilla:physics`. Empty: the instance trusts the positions that clients send. |
  | `game-mode` | `survival`, `creative`, `adventure` or `spectator`, given to a player who joins or enters. Empty: the mode is kept, and players join as spectators. |
  | `path` | The settings that storage gets, for example the folder of an Anvil world. |
  | `spawn` | `[x, y, z]`. Missing: the generator finds the spawn point; without a generator it is `[0.5, 64.0, 0.5]`. |

- A world with a `generator`, `storage`, `lighting` or `physics` loads chunks around its players, as far as `view-distance`, and sends them to the client in batches. A world with none of them stays a void world and sends no chunks. The server links `vanilla:overworld`, `vanilla:nether`, `vanilla:end`, `vanilla:anvil` and `vanilla:lighting` by plugin ID; a plugin can provide any of the three contracts instead. A name that no plugin provides stops the start with the name of the world and the key.
- `vanilla:overworld` makes terrain, surface, caves and biomes for the seed, block for block as vanilla does; features (ores, trees, plants and the rest) are placed, though not yet block for block as vanilla. It needs `data/vanilla` (`cargo xtask extract-data`). It is slower than vanilla: a chunk takes about 25 ms of one core, so a large new area takes a few seconds to fill in (see [performance](../design/performance.md)). With no `spawn`, the spawn point is the one that vanilla's search finds for the seed.
- A world with a `generator`, `storage` or `lighting` loads chunks around its players, as far as `view-distance`, and sends them to the client in batches. A world with none of the three stays a void world and sends no chunks. The server links `vanilla:overworld`, `vanilla:anvil` and `vanilla:lighting` by plugin ID; a plugin can provide any of the three contracts instead. A name that no plugin provides stops the start with the name of the world and the key.
- `vanilla:overworld` makes terrain, surface, caves and biomes for the seed, block for block as vanilla does; features (ores, trees, plants and the rest) are placed, though not yet block for block as vanilla; the blocks of structures are not in yet. It needs `data/vanilla` (`cargo xtask extract-data`). It is slower than vanilla: a chunk takes about 25 ms of one core, so a large new area takes a few seconds to fill in (see [performance](../design/performance.md)). With no `spawn`, the spawn point is the one that vanilla's search finds for the seed.
- The `[worlds]` table also has `view-distance` (10), `save-interval` (6000 ticks), `job-share` (50 percent) and `unload-delay` (600 ticks). The full list is in the [config reference](../reference/config.md).
- A world with `physics` checks every move and sets the player back when it goes too fast or into a block ([ADR 0199](../adr/0199-movement-validation-behind-the-movement-event.md)).
- When `vanilla:anvil` stores the default world, its folder also keeps each player's position, rotation and game mode in `players/data/`.
- A world has one provider of each contract. If two plugins provide the same contract in one world, the start stops and the message names both plugins, the world and the contract.
- A world ID is `namespace:name`, and it is the dimension name that the client sees. The `minecraft` namespace is reserved.
- With no world table the instance has one world, `loam:world`, the vanilla world above. For a void world write `[worlds."loam:world"]` with no keys; its spawn point is `[0.5, 64.0, 0.5]`.
- `default` must name a configured world. It can stay empty when only one world is configured.
- The config is refused if it lists more than `max` worlds. The join packet lists the persistent worlds as dimension names.
- Worlds from the config are persistent. A plugin with `host:worlds/manage` creates temporary worlds and unloads them; it cannot unload a persistent world or the default world. Unloading a world first moves its players to the default world.

## Entity and point of interest files

A vanilla world keeps entities in `entities/` and points of interest (beds, workstations, bells, hives, portals) in `poi/`, beside `region/`. Loam leaves them as they are: the server does not load or save them yet. The library that reads and writes them is described in the [crate README](../../crates/loam-storage/README.md).
## Open a world of an older version

Set `storage = "vanilla:anvil"` and `path` to the world folder, and start the instance. A world saved by 1.18 or newer is upgraded as the vanilla server upgrades it: `level.dat` and the folder layout when the world opens, each chunk when it loads. A world older than 1.18 is refused; upgrade it with the vanilla server (`--forceUpgrade`) first.

To upgrade every chunk ahead of time, stop the instance and run:

```sh
loam-server upgrade --config loam.toml --world loam:world
```

The log shows the progress. A second run changes nothing.

The originals of every changed file are in `<world>/upgrade-backup/<DataVersion>/`. Copy them back to undo the upgrade. With `keep-upgrade-backup = false` in `[worlds]`, the command removes the backup when the whole world is done. Entity, POI and player data move to their new places but are not upgraded yet.

## Move players

A plugin moves a player with `host:worlds/manage`. The client gets `respawn` with the new dimension name, its position at the new spawn point, the spawn point, and level chunks load start, so it leaves the loading screen at once ([ADR 0035](../adr/0035-respawn-sequence-for-a-world-change.md)). A move never disconnects a player. A move raises `loam:world/player-left` in the old world and `loam:world/player-entered` in the new one.

A world change shows in the client after the tick in which the plugin asked for it. A temporary world and its copies start at the end of the tick that created it.

## Templates and copies

A template is a world that temporary worlds are made from, for example a minigame arena. It is an Anvil world folder, made in vanilla or in Loam. Loam never writes to it.

```toml
[templates]
max-chunks = 4096            # the size limit of each template

[templates."example:arena"]
storage = "vanilla:anvil"
path    = "templates/arena"
preload = true               # load every chunk at start; default false: load on first use
```

- A template over `max-chunks` stops the start, with its size and the limit. The count is of stored chunks. A chunk that vanilla did not finish (below status `full`) is not part of the template.
- A storage that cannot open a world read-only cannot hold a template.
- Entities in a template are ignored.

A plugin with `host:worlds/manage` creates a copy. With the SDK:

```rust,ignore
let arena = ctx.create_world_from("example:match-1", &loam::WorldOptions::template("example:arena"))?;
```

| Option | Meaning |
|---|---|
| `spawn` | `x y z`. Empty: the spawn point of the template, or else of the default world. |
| `template` | A template ID. Without it the world starts empty. |
| `generator` | A generator for the chunks outside the template. Without it they are empty. It is a generator linked into the instance, such as `vanilla:overworld`, or a plugin generator that a configured world names. |
| `seed` | The seed for the generator, read as the config `seed` is. |

A copy starts at the end of the tick. Its changes live in memory and are gone when it unloads.

- `ctx.set_blocks(world, &blocks, updates)` (permission `host:blocks/write`) sets block states at the end of the tick. In a copy it loads the chunks that it writes; in other worlds a write to a chunk that is not loaded is left out. It works in the tick that creates the world.
- `ctx.reset_world(world)` puts the template's blocks back and raises `loam:world/reset`. The event's `player` field carries the world handle.
- `ctx.save_template(world, "example:arena-2", "templates/arena-2")` (permission `host:templates/write`) writes a copy as a new Anvil template. The path is relative, with no `..`, and does not exist yet or is empty. Add the template to the config to keep it after a restart.

## Run a plugin in each world

See [plugins](plugins.md#scope-and-worlds): `scope = "world"` and `worlds = [...]` in the plugin's table. An extension with no `worlds` list runs in the default world only.

## Try it

## Add a Nether world

A world with `type = "minecraft:the_nether"` is 256 blocks high from y 0, has no sky light, and the client shows it as the Nether. Its generator must support the type: `vanilla:nether` and `example:flat` do, `vanilla:overworld` does not and stops the start.

`vanilla:nether` makes the terrain, surface, lava sea, caves and biomes of the vanilla Nether for the seed, block for block and biome for biome. Features (glowstone, fungi, vines, ores) are placed, though not yet block for block as vanilla. Not in yet: structures: the decoration step runs in the parity check (`FeatureWorld`), not in the provider. The terrain fills y 0 to 127 under the bedrock roof, as in vanilla. With no `spawn`, the spawn point is the highest floor under the roof near x 0, z 0; vanilla has no world spawn in the Nether.

```toml
[worlds]
default = "loam:world"

[worlds."loam:world"]
generator = "vanilla:overworld"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
path      = "worlds/world"

[worlds."loam:world_nether"]
type      = "minecraft:the_nether"
generator = "vanilla:nether"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
path      = "worlds/world"        # the same save: the Nether is in dimensions/minecraft/the_nether
seed      = "loam"
```

Worlds with different types can share one `path`, as in a vanilla save. Two worlds with the same `path` and the same type stop the start. A plugin moves a player between them with `host:worlds/manage`; portals are not in.

To turn a vanilla generator off, set `"vanilla:nether" = false` in `[plugins]`, or `"vanilla:worldgen" = false` for all of them. A world that names a generator that is off stops the start.

## Add an End world

A world with `type = "minecraft:the_end"` is 256 blocks high from y 0 and the client shows it as the End. `vanilla:end` makes the vanilla End for the seed: the main island with its obsidian spikes, the ring of void, and the outer islands with their chorus plants. There is no dragon fight yet, so there are no end crystals and no exit portal.

```toml
[worlds."loam:world_the_end"]
type      = "minecraft:the_end"
generator = "vanilla:end"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
path      = "worlds/world"        # the same save: the End is in dimensions/minecraft/the_end
spawn     = [0.5, 128.0, 0.5]
```

## A generator that is a plugin

`generator` can also name a plugin that provides `loam:world-gen/api`. `cargo xtask plugins` builds `example:flat` (`plugins/example/flat`, a flat world as WebAssembly): copy `plugins/target/packages/loam_example_flat.wasm` into the plugin folder and set `generator = "example:flat"` and a `spawn` on the world. A world that names a generator that no plugin provides stops the start. To write one, see the [generators guide](sdk/generators.md).

## The example lobby: a steampunk skyport

`cargo xtask plugins` builds `loam_example_lobby.wasm`: one package with the world generator that builds a floating island and the game logic on it, which shows off the [kit](sdk/kit.md). Copy it from `plugins/target/packages/` into the plugin folder and use the config below. The `generator` line makes the island: without it the world is empty, and the lobby says so in chat and in the log.

```toml
[worlds]
default = "loam:lobby"

# The island is generated by example:lobby-island and lit like vanilla.
[worlds."loam:lobby"]
generator = "example:lobby-island"
lighting  = "vanilla:lighting"
physics   = "vanilla:physics"
game-mode = "adventure"
spawn     = [0.5, 101.0, 0.5]

[plugins."example:lobby"]
scope = "world"
worlds = ["loam:lobby", "example:match-*"]
permissions = { approved = ["host:log/write", "host:worlds/read", "host:worlds/manage", "host:players/message", "host:players/read", "host:display/write", "host:menus/write", "host:clients/manage", "host:blocks/read", "host:blocks/write", "host:settings/read"] }

[plugins."example:lobby-island"]
permissions = { approved = ["host:log/write", "host:worlds/read", "host:worlds/manage", "host:players/message", "host:players/read", "host:display/write", "host:menus/write", "host:clients/manage", "host:blocks/read", "host:blocks/write", "host:settings/read"] }

[plugins."example:matches"]
worlds = ["loam:lobby", "example:match-*"]
permissions = { approved = ["host:log/write", "host:worlds/read", "host:worlds/manage", "host:players/message", "host:players/read", "host:display/write", "host:menus/write", "host:clients/manage", "host:blocks/read", "host:blocks/write", "host:settings/read"] }
```

On the island:

- A clock tower, a boiler house, a gear workshop, market stalls, trees, a moored airship, and small rocks chained to the island, over a glowing engine underneath.
- A billboard south of the island greets in one language after another, drawn again in blocks every three seconds with `kit::blocktext`.
- A clock in blocks above the dock counts down to the next airship, and the boss bar shows the same.
- A player gets a title, a sidebar, a countdown to the next airship in a boss bar, and steam and spark particles.
- Right-click the **lectern** for the departures menu, which moves you to the clock tower, the boiler works, the airship deck or back to the plaza.
- Right-click the **bell** to ring it for everyone (three times in twenty seconds at most).
- Swing your arm to vent steam (once every three seconds).
- Right-click the **copper bulb** at the airship dock to join the arena list. Two players on the list go to a temporary world `example:match-1`, which unloads when both have left. The island effects stay off there.
- The match world is a copy of the template that the `template` setting of `example:matches` names (`settings = { template = "example:arena" }`, with a `[templates."example:arena"]` table), or an empty world without it.
- A player who falls off is put back at the plaza, and nobody can dig the island.

## The arena of the Mob Arena example

`cargo xtask plugins` builds `example:mob-arena` (`plugins/example/mob-arena`), a world that is baked into the plugin: see [its README](../../plugins/example/mob-arena/README.md).

## A SkyBlock world

`example:skyblock` (`plugins/example/skyblock`) builds the starting islands of Noobcrew's SkyBlock 2.1 map in an empty world. It holds the layout and the chest contents as code, after the [blueprints of the Minecraft Wiki](https://minecraft.wiki/w/Skyblock/Blueprints), and uses no file of the original map. Build it with `cargo xtask plugins` and copy `plugins/target/packages/loam_example_skyblock.wasm` into the plugin folder.

```toml
[worlds."loam:world"]
generator = "example:skyblock"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
path      = "worlds/skyblock"
spawn     = [0.5, 64.0, 0.5]
game-mode = "survival"

[worlds."loam:world_nether"]
type      = "minecraft:the_nether"
generator = "example:skyblock"
storage   = "vanilla:anvil"
lighting  = "vanilla:lighting"
path      = "worlds/skyblock"
spawn     = [0.5, 64.0, 0.5]

[worlds]
default = "loam:world"
```

| World | Islands | Chest |
|---|---|---|
| Overworld | The L-shaped island with the oak tree, over one bedrock block | Lava bucket, ice |
| Overworld | The sand island with a cactus, 64 blocks west | 10 obsidian, melon slice, pumpkin seeds |
| Nether | The glowstone island with a lit portal and two mushrooms | Birch sapling, sugar cane, ice |

- The blueprints give the shapes, not the positions: where the islands stand, including the 64 blocks to the sand island, is this plugin's choice.
- The chest contents are saved in the world in vanilla's format. Loam does not open chests yet, so players see the chests but cannot take from them; a vanilla server that opens the saved world can.
- Portals do nothing yet. A plugin moves a player to the Nether world with `host:worlds/manage`.
- The End is not supported: a world of that type stops the start.

## Slime worlds

`slime:storage` keeps a whole world in one file, for minigame maps from Paper servers. `path` is the file; a file that does not exist is created at the first save.

```toml
[worlds."loam:arena"]
storage  = "slime:storage"
lighting = "vanilla:lighting"
path     = "maps/arena.slime"
spawn    = [0.5, 64.0, 0.5]
```

- Loam reads Slime versions 12 and 13 and writes 13. Worlds from before 1.18 are refused. A world of an older Minecraft version than Loam's (26.4.1), back to 1.18, is upgraded as it is read. This includes maps from AdvancedSlimePaper builds for 26.3.
- The file does not keep the seed or spawn point, so set `spawn`.
- The whole world is in memory and every save rewrites the file: use it for small maps.
- Not yet checked against files of AdvancedSlimePaper, in either direction ([ADR 0192](../adr/0192-the-slime-format.md)). Keep a copy of the original map.
- Convert with `loam-server convert --from vanilla:anvil world --to slime:storage arena.slime`, or the other way round. Entities, block entities, POI and scheduled ticks come along.

## Polar worlds

`polar:storage` keeps a whole world in one [Polar](https://github.com/hollow-cube/polar) file. It suits small worlds such as lobbies and arenas: the world is in memory while it runs, and every save writes the whole file.

```toml
[worlds."loam:lobby"]
storage = "polar:storage"
path    = "worlds/lobby.polar"
spawn   = [0.5, 64.0, 0.5]
```

- A file that does not exist is an empty world. The first save creates it.
- A Polar file has no seed and no spawn point. Set `spawn`, or name a generator that finds one.
- A chunk that the file does not hold comes from the `generator`, as with Anvil.
- Files of Polar versions 1 to 8 are read. Data written by an older Minecraft, back to 1.18, is upgraded as it is read.
- The dimension type must have the same height as the file.
- Entities and scheduled ticks have no place in the format. User data of the world and of each chunk is kept.
- A Polar file cannot be a template yet: only `vanilla:anvil` opens read-only.

## Convert a world

`loam-server convert` copies the chunks of one world from one storage provider to another. Stop the cluster first, or the copy misses what it saves later.

```sh
loam-server convert --from vanilla:anvil world --to vanilla:anvil world-copy
```

`--from` and `--to` each take a storage ID and the `path` of the world. `--dimension` picks the dimension type (default `minecraft:overworld`), and `--config` names the config file that says where the extracted data is. The command reports the chunks that it wrote and anything the target format cannot hold. If it stops, run it again: chunks that the target has already are skipped.

To and from Polar:

```sh
loam-server convert --from vanilla:anvil world --to polar:storage lobby.polar
loam-server convert --from polar:storage lobby.polar --to vanilla:anvil world
```

A conversion into a whole-world format that stops starts again from the first chunk. Entities, which Anvil keeps in separate files that Loam does not read yet, and the seed and spawn point do not go into a Polar file.

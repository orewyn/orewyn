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
  | `type` | The dimension type. Only `minecraft:overworld` works in 0.1.0. |
  | `seed` | An integer, or text that is hashed as vanilla does. Empty picks a random seed that storage keeps. A seed that storage holds wins over the config. |
  | `generator` | A plugin ID that provides `loam:world-gen/api`. Empty: a void world. |
  | `storage` | A plugin ID that provides `loam:world-storage/api`. Empty: chunks stay in memory. Needs `path`. |
  | `lighting` | A plugin ID that provides `loam:lighting/api`. Empty: full sky light, no block light. |
  | `path` | The settings that storage gets, for example the folder of an Anvil world. |
  | `spawn` | `[x, y, z]`. Missing: the generator finds the spawn point; without a generator it is `[0.5, 64.0, 0.5]`. |

- A world with a `generator`, `storage` or `lighting` loads chunks around its players, as far as `view-distance`, and sends them to the client in batches. A world with none of the three stays a void world and sends no chunks. The server links `vanilla:overworld`, `vanilla:anvil` and `vanilla:lighting` by plugin ID; a plugin can provide any of the three contracts instead. A name that no plugin provides stops the start with the name of the world and the key.
- `vanilla:overworld` makes terrain, surface, caves and biomes for the seed, block for block as vanilla does; features (trees, ores, plants) are not in yet. It needs `data/vanilla` (`cargo xtask extract-data`). It is slow: a chunk takes about 200 ms of one core, so a new area fills in over a few seconds (see [performance](../design/performance.md)). With no `spawn`, the spawn point is the one that vanilla's search finds for the seed.
- The `[worlds]` table also has `view-distance` (10), `save-interval` (6000 ticks), `job-share` (50 percent) and `unload-delay` (600 ticks). The full list is in the [config reference](../reference/config.md).
- A world has one provider of each contract. If two plugins provide the same contract in one world, the start stops and the message names both plugins, the world and the contract.
- A world ID is `namespace:name`, and it is the dimension name that the client sees. The `minecraft` namespace is reserved.
- With no world table the instance has one world, `loam:world`, the vanilla world above. For a void world write `[worlds."loam:world"]` with no keys; its spawn point is `[0.5, 64.0, 0.5]`.
- `default` must name a configured world. It can stay empty when only one world is configured.
- The config is refused if it lists more than `max` worlds. The join packet lists the persistent worlds as dimension names.
- Worlds from the config are persistent. A plugin with `host:worlds/manage` creates temporary worlds and unloads them; it cannot unload a persistent world or the default world. Unloading a world first moves its players to the default world.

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

## Run a plugin in each world

See [plugins](plugins.md#scope-and-worlds): `scope = "world"` and `worlds = [...]` in the plugin's table. An extension with no `worlds` list runs in the default world only.

## Try it

## A generator that is a plugin

`generator` can also name a plugin that provides `loam:world-gen/api`. `cargo xtask plugins` builds `example:flat` (`plugins/example/flat`, a flat world as WebAssembly): copy `plugins/target/packages/loam_example_flat.wasm` into the plugin folder and set `generator = "example:flat"` and a `spawn` on the world. A world that names a generator that no plugin provides stops the start. To write one, see the [generators guide](sdk/generators.md).

`cargo xtask plugins` builds `plugins/example/lobby`. Copy `plugins/target/packages/loam_example_lobby.wasm` into the plugin folder and use:

```toml
[worlds]
default = "loam:lobby"
[worlds."loam:lobby"]

[plugins."example:lobby"]
scope = "world"
worlds = ["loam:lobby", "example:match-*"]
permissions = { approved = ["host:log/write", "host:worlds/read", "host:worlds/manage", "host:players/message", "host:bus/send"] }

[plugins."example:matches"]
worlds = ["loam:lobby", "example:match-*"]
permissions = { approved = ["host:log/write", "host:worlds/read", "host:worlds/manage", "host:players/message", "host:bus/send"] }
```

A player who joins is greeted with the world and the number of players in it. Two players who join go to a temporary world `example:match-1`, where the lobby copy greets them again. The world unloads when both have left.

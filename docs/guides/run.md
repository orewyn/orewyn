# Run Loam

This guide takes a fresh clone to a running instance that a Minecraft client can join. What you get is an **early preview**, not version 1.0.0: a client connects and looks around a vanilla overworld, and plugins run. There is no gameplay yet.

## What you need

- A Minecraft Java Edition **26.4.1** client. No other version can join.
- [rustup](https://rustup.rs).
- [Java 25](https://adoptium.net) or newer, once, for the vanilla data.
- Network access for the build and the data, and to Mojang's session service while the instance runs in online mode.

## Build, fetch the data, run

```sh
git clone https://github.com/ImTomEddy/loam.git
cd loam
cargo build --release
cargo xtask extract-data          # add --java <path> if `java` is older than 25
./target/release/loam-server
```

The first start writes `loam.toml` with every key at its default and a comment on each ([reference](../reference/config.md)). Run it from the repository root, or set `data-dir` to the `data/vanilla` folder.

Add `localhost:25565`, or the machine's address, in the client's multiplayer screen. Stop with Ctrl+C: the world saves, and connected players see "Server closed".

## Settings that matter first

| Key | Default | Note |
|---|---|---|
| `online-mode` | `true` | Mojang checks each player. `false` lets anyone join under any name: use it only on a machine that nobody else can reach. |
| `motd`, `max-players`, `favicon` | | The server list entry. |
| `port`, `bind` | `25565`, `0.0.0.0` | |
| `worlds.view-distance` | `10` | Lower it on a small machine: new terrain loads faster. |

The default world is a vanilla overworld in `worlds/world`, with a random seed that the world keeps. To open a world that vanilla 26.4.1 saved, copy it first and point `path` at the copy ([worlds](worlds.md)). Loam writes to the folder that it opens.

## Memory

An instance with the default world uses about 30 MB before a player joins, and about 90 MB with a few players at view distance 8. Most of the difference is not the chunks (30 KB each) but memory that chunk generation frees and the system allocator keeps. On Linux with glibc, start the instance with

```sh
MALLOC_ARENA_MAX=2 MALLOC_TRIM_THRESHOLD_=131072 ./target/release/loam-server
```

to give that memory back: about half the resident size, for about a tenth more CPU while new terrain generates ([measurements](../design/performance.md#memory-010)).

## Plugins

`cargo xtask plugins` builds the example plugins into `plugins/target/packages/`. Copy the `loam_example_*.wasm` files into a `plugins` folder next to `loam.toml`, and take the settings from [example-plugins.toml](../examples/example-plugins.toml). See the [plugin guide](plugins.md).

## What works

- The server list entry, and login with compression and encryption.
- Joining the vanilla overworld: terrain, caves, biomes and light, with chunks that follow the player. For three recorded seeds, 182 generated chunks matched vanilla 26.4.1 block for block.
- Saving the world, and loading it again after a restart.
- Opening a vanilla 26.4.1 world: for 81 chunks, what Loam sends matched what the vanilla server sends, apart from block entities (below) and blocks that vanilla changed between the recordings.
- Plugins: the example plugins start and change the server list, and reload while the instance runs.

## What does not work

- **Players are spectators.** They fly through blocks. No breaking, placing, inventory, crafting, health or damage.
- **Players do not see each other.** There are no entities and no mobs. Names show in the player list.
- No chat or commands.
- Generated terrain has no trees, ores, plants or other features, and no structures. No Nether or End generation. No portals.
- Block entities are not sent: in a loaded vanilla world, chests, spawners, sculk sensors and signs may look wrong or be missing.
- Only worlds saved by 26.4.1 open. Older worlds are not upgraded.
- Time of day and weather do not change.
- While new terrain generates, the instance runs under 20 ticks a second. On a 4-core machine the first join of a new world took about 12 seconds for 441 chunks, with ticks of about 100 ms. Loading saved chunks does not do this.

## Check with a real client

Every test so far uses Loam's own test client, which shares Loam's packet definitions. These packets were compared with the vanilla server, but nobody has yet joined with the Minecraft client. Before you show it to anyone:

1. The server list shows the entry and a ping.
2. You join with a real account in online mode.
3. Terrain appears and there is no kick or client error. Look at the client's `logs/latest.log` for chunk or packet errors.
4. Lighting looks right on the surface, in caves and high above the terrain.
5. Fly a few hundred blocks: chunks load ahead of you and the old ones unload.
6. Stay connected for 15 minutes.
7. Restart the instance and join again: the same terrain is there.

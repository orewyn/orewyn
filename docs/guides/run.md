# Run orewyn

This guide takes a fresh clone to a running instance that a Minecraft client can join. What you get is an **early preview**, not version 1.0.0: a client walks around a vanilla overworld with other players, breaks and places blocks, uses an inventory, chests, crafting and furnaces, chats and runs commands, and plugins run. There are no mobs, dropped items, health or damage yet.

## What you need

- A Minecraft Java Edition **26.4.1** client. No other version can join.
- [rustup](https://rustup.rs).
- [Java 25](https://adoptium.net) or newer, once, for the vanilla data.
- Network access for the build and the data, and to Mojang's session service while the instance runs in online mode.

## Build, fetch the data, run

```sh
git clone https://github.com/orewyn/orewyn.git
cd orewyn
cargo build --release
cargo xtask extract-data          # add --java <path> if `java` is older than 25
./target/release/orewyn
```

The first start writes `orewyn.toml` with every key at its default and a comment on each ([reference](../reference/config.md)). Run it from the repository root, or set `data-dir` to the `data/vanilla` folder.

Add `localhost:25565`, or the machine's address, in the client's multiplayer screen. Stop with Ctrl+C: the world saves, and connected players see "Server closed".

## Settings that matter first

| Key | Default | Note |
|---|---|---|
| `online-mode` | `true` | Mojang checks each player. `false` lets anyone join under any name: use it only on a machine that nobody else can reach. |
| `motd`, `max-players`, `favicon` | | The server list entry. |
| `port`, `bind` | `25565`, `0.0.0.0` | |
| `worlds.view-distance` | `10` | Lower it on a small machine: new terrain loads faster. |

The default world is a vanilla overworld in `worlds/world`, with a random seed that the world keeps. To open a world that vanilla 26.4.1 saved, copy it first and point `path` at the copy ([worlds](worlds.md)). orewyn writes to the folder that it opens.

Other setups to copy are in [examples/](../../examples/).

## Memory

An instance with the default world uses about 30 MB before a player joins, and about 90 MB with a few players at view distance 8. Most of the difference is not the chunks (30 KB each) but memory that chunk generation frees and the system allocator keeps. On Linux with glibc, start the instance with

```sh
MALLOC_ARENA_MAX=2 MALLOC_TRIM_THRESHOLD_=131072 ./target/release/orewyn
```

to give that memory back: about half the resident size, for about a tenth more CPU while new terrain generates ([measurements](../design/performance.md#memory-010)).

## Plugins

`cargo xtask plugins` builds the example plugins into `plugins/target/packages/`. Copy the `orewyn_example_*.wasm` files into a `plugins` folder next to `orewyn.toml`, and take the settings from the [example-plugins configuration](../../examples/example-plugins/). See the [plugin guide](plugins.md).

## What works

- The server list entry, and login with compression and encryption.
- Joining the vanilla overworld: terrain, caves, biomes, light, ores, trees and plants, with chunks that follow the player. Features are not yet block for block as vanilla places them ([reference chunks](reference-chunks.md)).
- Nether and End worlds (`type = "minecraft:the_nether"` or `"minecraft:the_end"`, see [worlds](worlds.md)). The End matches vanilla for the same seed; Nether features do not yet.
- Saving the world, and loading it again after a restart.
- Opening a vanilla world saved by 26.4.1. A world from 1.18 or newer is upgraded as it opens ([worlds](worlds.md#open-a-world-of-an-older-version)).
- Temporary worlds made from templates, and worlds in the Polar or Slime format.
- Walking in survival mode (the default world), with other players visible; impossible moves and moves into blocks are set back. Position, rotation and game mode survive a restart.
- Breaking and placing blocks in creative and survival mode, with neighbour rules and light updates.
- A survival inventory, chests, barrels, hoppers, dispensers, shulker boxes, crafting, furnaces and tools.
- Chat, vanilla commands that need no mobs (type `op YourName` in the terminal to use `/gamemode` and F3+F4), operator levels, bans and the whitelist, and the day cycle ([commands](commands.md)).
- Plugins: the example plugins start and change the server list, and reload while the instance runs.

## What does not work

- No entities or mobs other than players, so no dropped items: a block that breaks drops nothing. No health or damage.
- No fluid flow, climbing, block effects on movement or elytra physics.
- Jigsaw structures such as villages and bastion remnants, strongholds, mineshafts, Nether fortresses, nether fossils, woodland mansions, end cities, temples, swamp huts, igloos, ruined portals and the ocean structures (monuments, ruins, shipwrecks, buried treasure) place their blocks: the others shape the terrain at most. No mobs come with them, ruined portals do not light, and there is no dragon fight.
- Block entities are sent with their data, but nothing runs a spawner, a bee nest or a gateway yet, a chest with a loot table opens empty, and a block that a player or plugin places gets no block entity.
- Weather does not change.
- Generating new terrain is slower than vanilla. While many players enter new terrain at once, chunks arrive late and ticks can pass 50 ms ([measurements](../design/performance.md#worlds-010)). Loading saved chunks costs far less.
- A save runs inside a tick, so a tick with many changed chunks to save is long ([measurements](../design/performance.md#saving-010)).

## Check with a real client

Every test so far uses orewyn's own test client, which shares orewyn's packet definitions. These packets were compared with the vanilla server, but nobody has yet joined with the Minecraft client. Before you show it to anyone:

1. The server list shows the entry and a ping.
2. You join with a real account in online mode.
3. Terrain appears and there is no kick or client error. Look at the client's `logs/latest.log` for chunk or packet errors.
4. Lighting looks right on the surface, in caves and high above the terrain.
5. Walk, sprint, jump and swim, then fly a few hundred blocks in creative: you are never set back without reason, and chunks load ahead of you.
6. With a second player: you see each other, chat arrives, and a block that one breaks or places shows for both. Try `/gamemode`, `/time set night` and `/tp`.
7. Stay connected for 15 minutes.
8. Restart the instance and join again: the same terrain is there.

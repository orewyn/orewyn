<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="docs/brand/orewyn-wordmark-on-light.svg" width="360">
</picture>

# orewyn

orewyn is an open-source Minecraft server platform, written from scratch in Rust.

## Status

orewyn is an **early preview**, not version 1.0.0. A vanilla Java Edition **26.4.1** client (protocol 779) can:

- see the instance in its server list, with MOTD, favicon, version and player counts;
- log in, in online mode (Mojang session check, encryption) or offline mode;
- join the default world, a flat world saved as Anvil in `worlds/world`, or with the generator plugin `fallow:world-gen` a vanilla world, walk around it in survival mode and see the other players;
- join a Nether or End world (`type = "minecraft:the_nether"` or `"minecraft:the_end"`), and travel there through Nether and end portals;
- break and place blocks in creative and survival mode, and use a survival inventory, chests, barrels, hoppers, dispensers, shulker boxes, the loot chests of structures, crafting, furnaces with their experience, and tools, drop and pick up items, collect experience orbs, and get vanilla's drops from blocks;
- chat and use vanilla commands;
- see what plugins add: server list changes, messages, titles, boss bars and more.

Players get hungry, eat and heal as in vanilla. Mobs spawn and despawn as in vanilla but do not act yet, though [a plugin can make its own](docs/guides/sdk/mobs.md) that walk, choose and spawn by themselves. The [run guide](docs/guides/run.md) lists what works and what does not. orewyn encodes and decodes every packet of 26.4.1 in both directions, from a schema in `schema/java/`.

Where the milestones stand:

| Milestone | State |
|---|---|
| 0.0.10, 0.0.11: control and display for plugins | Done. |
| 0.0.12: events for what a client does | In progress: movement and pings. |
| [0.1.0](docs/milestones/0.1.0.md): overworld, Anvil, light | Built. Terrain and light match vanilla on the recorded chunks, and features differ in 2 blocks ([known gaps](docs/design/roadmap.md#known-gaps-of-01)). |
| [0.1.1](docs/milestones/0.1.1.md): Nether | Built: terrain, features and light match vanilla on the recorded chunks. |
| [0.1.2](docs/milestones/0.1.2.md): the End | Done, without the dragon fight. The terrain of vanilla now comes from the plugin `fallow:world-gen` ([ADR i1535](docs/adr/i1535-the-core-does-not-generate-vanilla-terrain.md)). |
| [0.1.3](docs/milestones/0.1.3.md): temporary worlds from templates | Done ([worlds guide](docs/guides/worlds.md#templates-and-copies)). |
| [0.1.4](docs/milestones/0.1.4.md): upgrades of worlds from 1.18 on | Done ([how](docs/guides/worlds.md#open-a-world-of-an-older-version)). |
| [0.1.5](docs/milestones/0.1.5.md): structures | In progress: structure starts in all three dimensions, the terrain around them, and the blocks of jigsaw structures (all of them, camps included), strongholds, mineshafts, Nether fortresses, nether fossils, woodland mansions, end cities, ocean structures, desert pyramids, jungle temples, swamp huts, igloos and ruined portals. The mobs that their templates hold spawn only as the plugin mobs that look like them. |
| 0.2.x: players, blocks, inventories, commands | In progress: walking, breaking and placing, inventories and commands work; no real vanilla client has checked them. |

A world can also be stored in one [Polar](docs/guides/worlds.md#polar-worlds) or [Slime](docs/guides/worlds.md#slime-worlds) file, which can also be the [template](docs/guides/worlds.md#templates-and-copies) of temporary worlds, and `orewyn convert` copies worlds between storage formats. Large worlds can keep their terrain in [Linear](docs/guides/worlds.md#linear-worlds) region files, which are much smaller than Anvil's. [Redstone](docs/design/redstone.md) dust, torches, repeaters, comparators, levers, buttons, pressure plates, tripwires, pistons, observers, note blocks, bells, copper bulbs and the blocks that they switch work as in vanilla. After the 0.1.x and 0.2.x milestones come entities and mobs, the rest of redstone, full survival, the proxy, hardening and more world formats. Every version up to 1.0.0 has a plan: see the [roadmap](docs/design/roadmap.md) and the [milestone prompts](docs/milestones/).

## Build

You need [rustup](https://rustup.rs) (or `brew install rustup`); a Rust from another package manager cannot add the plugin target. The toolchain version is pinned in `rust-toolchain.toml`, so rustup installs the right one for you. Building the plugins also needs the `wasm32-wasip2` target. `rust-toolchain.toml` lists it, but a toolchain that rustup installed earlier lacks it: run `rustup target add wasm32-wasip2` once.

```sh
git clone https://github.com/orewyn/orewyn.git
cd orewyn
cargo build --release
```

The binary is `target/release/orewyn` (`orewyn.exe` on Windows). The build needs no Minecraft files.

## Get the vanilla data

orewyn needs some data from the vanilla game (registries and tags). It is Mojang's work, so it is not in this repository. Fetch it once with:

```sh
cargo xtask extract-data
```

This needs [Java 25](https://adoptium.net) or newer and network access. It downloads the official server jar from Mojang, checks it, runs Mojang's data generator and writes `data/vanilla/26.4.1/`, including the light properties and collision shapes of every block (run it again after an update that adds one) and a set of worlds that the vanilla light engine lit, which the lighting tests compare with ([what it writes](docs/guides/vanilla-data.md)). Run the binary from the repository root, or set `data-dir` in the config to point at `data/vanilla`.

## Configure

orewyn reads a TOML file: the one `--config` names, or `orewyn.toml` in the current directory. If the file does not exist, orewyn creates it with every key at its default and a comment on each, then starts. A small config:

```toml
bind = "0.0.0.0"
port = 25565
motd = "An orewyn server"
favicon = "server-icon.png"   # optional, a 64x64 PNG
max-players = 20
online-mode = true
compression-threshold = 256   # -1 turns compression off
```

Every key, its type and its default are listed in [docs/reference/config.md](docs/reference/config.md). The [run guide](docs/guides/run.md) takes a fresh clone to a running instance, and lists what works and what does not.

## Run

```sh
./target/release/orewyn --config orewyn.toml
```

Then add `localhost` (or the server's address) in the Minecraft multiplayer screen. Stop the server with Ctrl+C; connected players see "Server closed".

Set `RUST_LOG=debug` for more detailed logs.

Offline mode (`online-mode = false`) skips the Mojang session check. Use it only for development: anyone can join with any name.

## Chat and commands

Players chat and run vanilla's commands; the operators, bans and whitelist use vanilla's files. See [docs/guides/commands.md](docs/guides/commands.md).
To run behind a Velocity proxy, see the [guide](docs/guides/velocity.md). orewyn's own proxy takes players to its game instances and moves them between them without a reconnect. A proxy plugin can also send a player to a Paper or vanilla server, and Paper gets their real identity ([external instances](docs/guides/clusters.md#external-instances)). The proxy is not finished ([clusters](docs/guides/clusters.md)).

## Plugins

Plugins are WebAssembly components (`.wasm` packages). The plugins in this repository are the test plugins in `test/plugins/`. The instance is complete without any of them ([principles](docs/design/principles.md#standalone)). There is no vanilla world foundation plugin yet: vanilla gameplay (blocks, worlds, mobs) is not built, so there is nothing of that kind to compile.

### Write a plugin

[`cargo orewyn new`](docs/guides/sdk/getting-started.md) makes a plugin from a template, and `cargo orewyn build` writes its package.

### Build the bundled plugins

```sh
rustup target add wasm32-wasip2   # once; cargo xtask plugins checks and tells you if it is missing
cargo xtask plugins
```

This builds the test plugins for `wasm32-wasip2` and writes the packages to `test/plugins/target/packages/`. The tests load them from there.

### Install and enable a plugin

1. Copy the package into the plugin folder, `plugins` next to `orewyn.toml` by default (`plugins.dir` changes it):

   ```sh
   mkdir -p plugins
   cp /path/to/my_plugin.wasm plugins/
   ```

2. A plugin with no setting in the config is on. By default `plugins.approve-all-permissions = true`, so every plugin gets the permissions it asks for, and the server logs a warning at start. Set it to `false` to approve permissions one by one: a plugin then stays off until its table lists each permission it requests:

   ```toml
   [plugins]
   approve-all-permissions = false

   [plugins."namespace:name"]
   enabled = true
   permissions = { approved = ["host:players/read"] }
   ```

   Turn a plugin off with `"namespace:name" = false` under `[plugins]`.
3. Start the server. The log names each plugin that starts, and why one does not.

See [docs/guides/plugins.md](docs/guides/plugins.md) for permissions, limits, scope and worlds.

## Develop

- [CONTRIBUTING.md](CONTRIBUTING.md): how to make a change.
- [AGENTS.md](AGENTS.md): commands and rules, for humans and coding agents alike.
- [docs/](docs/README.md): design, decisions and guides.
- [SECURITY.md](SECURITY.md): how to report a flaw. The security standards are in [docs/design/security.md](docs/design/security.md).

Run the tests of the files you changed with `cargo xtask check --changed` ([install nextest](https://nexte.st) once: `cargo install cargo-nextest --locked`). The full run, on main only, is `OREWYN_FULL_CHECK=1 cargo xtask check`.

## Licence

orewyn's code is MIT licensed ([LICENSE](LICENSE)). The `data/vanilla/` directory contains data from Minecraft, owned by Mojang, and is not covered by that licence ([LICENSE](LICENSE)). orewyn is not an official Minecraft product and is not associated with Mojang or Microsoft.

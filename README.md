# orewyn

orewyn is an open-source Minecraft server platform, written from scratch in Rust.

## Status

orewyn is an **early preview**, not version 1.0.0. A vanilla Java Edition **26.4.1** client (protocol 779) can:

- see the instance in its server list, with MOTD, favicon, version and player counts;
- log in, in online mode (Mojang session check, encryption) or offline mode;
- join the default world, a vanilla overworld (terrain, caves, biomes, ores, trees and plants for the seed) saved as Anvil in `worlds/world`, walk around it in survival mode and see the other players;
- join a Nether or End world (`type = "minecraft:the_nether"` or `"minecraft:the_end"`);
- break and place blocks in creative and survival mode, and use a survival inventory, chests, barrels, hoppers, dispensers, shulker boxes, crafting, furnaces and tools;
- chat and use vanilla commands;
- see what plugins add: server list changes, messages, titles, boss bars and more.

There are no mobs, dropped items or health yet, and only some structures. The [run guide](docs/guides/run.md) lists what works and what does not. orewyn encodes and decodes every packet of 26.4.1 in both directions, from a schema in `schema/java/`.

Where the milestones stand:

| Milestone | State |
|---|---|
| 0.0.10, 0.0.11: control and display for plugins | Done. |
| 0.0.12: events for what a client does | In progress: movement and pings. |
| [0.1.0](docs/milestones/0.1.0.md): overworld, Anvil, light | In progress. Terrain matches vanilla; features are not yet exact and new chunks are slower than in vanilla. |
| [0.1.1](docs/milestones/0.1.1.md): Nether | In progress: feature parity is open. |
| [0.1.2](docs/milestones/0.1.2.md): the End | Done, without the dragon fight: `vanilla:end` matches the vanilla server for the same seed. |
| [0.1.3](docs/milestones/0.1.3.md): temporary worlds from templates | Done ([worlds guide](docs/guides/worlds.md#templates-and-copies)). |
| [0.1.4](docs/milestones/0.1.4.md): upgrades of worlds from 1.18 on | Done ([how](docs/guides/worlds.md#open-a-world-of-an-older-version)). |
| [0.1.5](docs/milestones/0.1.5.md): structures | In progress: structure starts in all three dimensions, the terrain around them, and the blocks of jigsaw structures (all of them, camps included), strongholds, mineshafts, Nether fortresses, nether fossils, woodland mansions, end cities and ocean structures. |
| 0.2.x: players, blocks, inventories, commands | In progress: walking, breaking and placing, inventories and commands work; no real vanilla client has checked them. |

A world can also be stored in one [Polar](docs/guides/worlds.md#polar-worlds) or [Slime](docs/guides/worlds.md#slime-worlds) file (Slime is not yet checked against files of other tools), and `orewyn convert` copies worlds between storage formats. After the 0.1.x and 0.2.x milestones come entities and mobs, redstone, full survival, the proxy, hardening and more world formats. Every version up to 1.0.0 has a plan: see the [roadmap](docs/design/roadmap.md) and the [milestone prompts](docs/milestones/).

## Build

You need [rustup](https://rustup.rs) (or `brew install rustup`); a Rust from another package manager cannot add the plugin target. The toolchain version is pinned in `rust-toolchain.toml`, so rustup installs the right one for you. One dependency lives in a SHA-256 git repository, which released Cargo cannot fetch yet: run `sh tools/sha256-cargo.sh` once before the first build ([why](docs/adr/0605-satchel-in-its-own-repository.md)). Building the plugins also needs the `wasm32-wasip2` target. `rust-toolchain.toml` lists it, but a toolchain that rustup installed earlier lacks it: run `rustup target add wasm32-wasip2` once.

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

This needs [Java 25](https://adoptium.net) or newer and network access. It downloads the official server jar from Mojang, checks it, runs Mojang's data generator and writes `data/vanilla/26.4.1/`, including the light properties and collision shapes of every block (run it again after an update that adds one) and a set of worlds that the vanilla light engine lit, which the lighting tests compare with. Run the binary from the repository root, or set `data-dir` in the config to point at `data/vanilla`.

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

Ready-made setups, such as a public instance, a void lobby or local development, are in [examples/](examples/). Every key, its type and its default are listed in [docs/reference/config.md](docs/reference/config.md). The [run guide](docs/guides/run.md) takes a fresh clone to a running instance, and lists what works and what does not.

## Run

```sh
./target/release/orewyn --config orewyn.toml
```

Then add `localhost` (or the server's address) in the Minecraft multiplayer screen. Stop the server with Ctrl+C; connected players see "Server closed".

Set `RUST_LOG=debug` for more detailed logs.

Offline mode (`online-mode = false`) skips the Mojang session check. Use it only for development: anyone can join with any name.

## Chat and commands

Players chat and run vanilla's commands; the operators, bans and whitelist use vanilla's files. See [docs/guides/commands.md](docs/guides/commands.md).
To run behind a Velocity proxy, see the [guide](docs/guides/velocity.md).

## Plugins

Plugins are WebAssembly components (`.wasm` packages). The plugins in the repository today are the test and example plugins in `plugins/`, and the first-party anti-cheat in [plugins/anticheat](plugins/anticheat/README.md): one plugin with a login gate against bot attacks and client checks against self-announcing cheat clients (game or proxy), and movement checks (game) that predict each move from the vanilla rules, refuse the impossible ones and kick repeat offenders. Build it with `cargo orewyn build` in its folder. There is no vanilla world foundation plugin yet: vanilla gameplay (blocks, worlds, mobs) is not built, so there is nothing of that kind to compile.

### Build the bundled plugins

```sh
rustup target add wasm32-wasip2   # once; cargo xtask plugins checks and tells you if it is missing
cargo xtask plugins
```

This builds every crate in `plugins/` for `wasm32-wasip2` and writes the packages to `plugins/target/packages/`: `orewyn_example_status.wasm` (server list changes), and `orewyn_example_lobby.wasm` (a [steampunk skyport lobby](docs/guides/worlds.md#the-example-lobby-a-steampunk-skyport): the island, its effects and menu, and a match maker). `orewyn_example_lucky_block.wasm` is a lucky block game, set up in [examples/lucky-block](examples/lucky-block/).

### Install and enable a plugin

1. Copy the package into the plugin folder, `plugins` next to `orewyn.toml` by default (`plugins.dir` changes it):

   ```sh
   mkdir -p plugins
   cp plugins/target/packages/orewyn_example_status.wasm plugins/
   ```

2. A plugin with no setting in the config is on. By default `plugins.approve-all-permissions = true`, so every plugin gets the permissions it asks for, and the server logs a warning at start. Set it to `false` to approve permissions one by one: a plugin then stays off until its table lists each permission it requests. For the example status plugin:

   ```toml
   [plugins]
   approve-all-permissions = false

   [plugins."example:status/sample"]
   enabled = true
   permissions = { approved = ["host:players/read"] }
   ```

   Turn a plugin off with `"example:status" = false` under `[plugins]`. [`plugins/example/bedwars`](plugins/example/bedwars/README.md) is a minigame with its own map; build it with `cargo orewyn build` in its folder. A full config for the example plugins is in [examples/example-plugins](examples/example-plugins/).
3. Start the server. The log names each plugin that starts, and why one does not.

See [docs/guides/plugins.md](docs/guides/plugins.md) for permissions, limits, scope and worlds.

## Develop

- [CONTRIBUTING.md](CONTRIBUTING.md): how to make a change.
- [AGENTS.md](AGENTS.md): commands and rules, for humans and coding agents alike.
- [docs/](docs/README.md): design, decisions and guides.
- [SECURITY.md](SECURITY.md): how to report a flaw. The security standards are in [docs/design/security.md](docs/design/security.md).

Run the tests with `cargo nextest run --workspace` ([install nextest](https://nexte.st) once: `cargo install cargo-nextest --locked`) and the doc tests with `cargo test --workspace --doc`.

## Licence

orewyn's code is MIT licensed ([LICENSE](LICENSE)). The `data/vanilla/` directory contains data from Minecraft, owned by Mojang, and is not covered by that licence. See [data/vanilla/NOTICE](data/vanilla/NOTICE). orewyn is not an official Minecraft product and is not associated with Mojang or Microsoft.

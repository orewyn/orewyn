# Loam

Loam is an open-source Minecraft server platform, written from scratch in Rust. The name comes from loam, the rich soil that everything grows from: the core is the soil, and plugins grow on it.

## Status

Loam is an **early preview**, not version 1.0.0. A vanilla Java Edition **26.4.1** client (protocol 779) can:

- see the instance in its server list, with MOTD, favicon, version and player counts;
- log in, in online mode (Mojang session check, encryption) or offline mode;
- join the default world, a vanilla overworld (terrain, caves, biomes, ores, trees and plants for the seed) saved as Anvil in `worlds/world`, walk around it in survival mode and see the other players;
- join a Nether world (`type = "minecraft:the_nether"`, terrain, caves, biomes and features for the seed);
- see what plugins add: server list changes, messages, titles, boss bars and more.

In creative and survival mode (the `game-mode` key of a world) players break and place blocks, with vanilla placement and neighbour rules; chat and vanilla commands work. Worlds can also be stored in the Slime format (`slime:storage`, not yet checked against files of other tools; see the [worlds guide](docs/guides/worlds.md#slime-worlds)). There are inventories, chests, crafting and furnaces; there are no mobs or dropped items yet. The [run guide](docs/guides/run.md) has the full list. Loam encodes and decodes every packet of 26.4.1 in both directions, from a schema in `schema/java/`.

Of milestone 0.2.4, chat, vanilla commands that need no blocks or items, operator levels, bans and the whitelist, plugin commands and the day cycle are built; no real vanilla client has checked them yet. Done beside the worlds track: 0.0.10 gives plugins control of a player's connection (kick, setback, game mode, client information, latency, settings) for the anti-cheat plugin, and 0.0.11 lets them show styled messages, the action bar, titles, boss bars, a sidebar, teams and particles. 0.0.12, in progress, raises events for what a client does, starting with each movement (cancellable) and pings. 0.2.0, in progress, lets players walk: they see each other, worlds set a game mode, positions are saved, impossible moves are set back and plugins send custom payloads. 0.2.1, in progress, lets them break and place blocks. Of 0.2.3, the queue of scheduled ticks and the random tick dispatcher are built; no vanilla block uses them yet. 0.2.2, in progress, gives players a survival inventory, `give` and `clear`, chests, barrels, hoppers, dispensers and shulker boxes, crafting, furnaces and tools; the [milestone prompt](docs/milestones/0.2.2.md) lists what is open. 0.1.2, the End without its dragon fight, is done: `vanilla:end` matches the vanilla server for the same seed. Next: the 0.1.x milestones give worlds their ground: vanilla generation for the overworld, the Nether and the End, Anvil loading and saving, lighting, templates, upgrades and structures. After them come entities and mobs, redstone, full survival, the proxy, hardening and more world formats. A world can also be stored in one [Polar](docs/guides/worlds.md#polar-worlds) file, and `loam-server convert` copies worlds between storage formats. Every version up to 1.0.0 has a plan: see the [roadmap](docs/design/roadmap.md) and the [milestone prompts](docs/milestones/).
Done beside the worlds track: 0.0.10 gives plugins control of a player's connection (kick, setback, game mode, client information, latency, settings) for the anti-cheat plugin, and 0.0.11 lets them show styled messages, the action bar, titles, boss bars, a sidebar, teams and particles. 0.0.12, in progress, raises events for what a client does, starting with each movement (cancellable) and pings. 0.1.4 upgrades worlds saved by Java 1.18 and newer as they open ([how](docs/guides/worlds.md#open-a-world-of-an-older-version)). Next: the 0.1.x milestones give worlds their ground: vanilla generation for the overworld, the Nether and the End, Anvil loading and saving, lighting, templates, upgrades and structures. After them come blocks and players, entities and mobs, redstone, full survival, the proxy, hardening and more world formats. Every version up to 1.0.0 has a plan: see the [roadmap](docs/design/roadmap.md) and the [milestone prompts](docs/milestones/).

Also done: 0.1.3 makes temporary worlds from templates. A plugin creates a copy of an Anvil world declared in `[templates]`, writes blocks in it, resets it or saves it as a new template, and copies share the template's chunks until they write them ([worlds guide](docs/guides/worlds.md#templates-and-copies)).

## Build

You need [rustup](https://rustup.rs) (or `brew install rustup`); a Rust from another package manager cannot add the plugin target. The toolchain version is pinned in `rust-toolchain.toml`, so rustup installs the right one for you. Building the plugins also needs the `wasm32-wasip2` target. `rust-toolchain.toml` lists it, but a toolchain that rustup installed earlier lacks it: run `rustup target add wasm32-wasip2` once.

```sh
git clone https://github.com/ImTomEddy/loam.git
cd loam
cargo build --release
```

The binary is `target/release/loam-server` (`loam-server.exe` on Windows). The build needs no Minecraft files.

## Get the vanilla data

Loam needs some data from the vanilla game (registries and tags). It is Mojang's work, so it is not in this repository. Fetch it once with:

```sh
cargo xtask extract-data
```

This needs [Java 25](https://adoptium.net) or newer and network access. It downloads the official server jar from Mojang, checks it, runs Mojang's data generator and writes `data/vanilla/26.4.1/`, including the light properties and collision shapes of every block (run it again after an update that adds one) and a set of worlds that the vanilla light engine lit, which the lighting tests compare with. Run the binary from the repository root, or set `data-dir` in the config to point at `data/vanilla`.

## Configure

Loam reads a TOML file: the one `--config` names, or `loam.toml` in the current directory. If the file does not exist, Loam creates it with every key at its default and a comment on each, then starts. A small config:

```toml
bind = "0.0.0.0"
port = 25565
motd = "A Loam server"
favicon = "server-icon.png"   # optional, a 64x64 PNG
max-players = 20
online-mode = true
compression-threshold = 256   # -1 turns compression off
```

Ready-made setups, such as a public instance, a void lobby or local development, are in [examples/](examples/). Every key, its type and its default are listed in [docs/reference/config.md](docs/reference/config.md). The [run guide](docs/guides/run.md) takes a fresh clone to a running instance, and lists what works and what does not.

## Run

```sh
./target/release/loam-server --config loam.toml
```

Then add `localhost` (or the server's address) in the Minecraft multiplayer screen. Stop the server with Ctrl+C; connected players see "Server closed".

Set `RUST_LOG=debug` for more detailed logs.

Offline mode (`online-mode = false`) skips the Mojang session check. Use it only for development: anyone can join with any name.

## Chat and commands

Players chat and run vanilla's commands; the operators, bans and whitelist use vanilla's files. See [docs/guides/commands.md](docs/guides/commands.md).
To run behind a Velocity proxy, see the [guide](docs/guides/velocity.md).

## Plugins

Plugins are WebAssembly components (`.wasm` packages). The plugins in the repository today are the test and example plugins in `plugins/`, and the first-party anti-cheat in [plugins/anticheat](plugins/anticheat/README.md): a login gate against bot attacks and client checks against self-announcing cheat clients (game or proxy), and movement checks with setback and kick (game). Build each with `cargo loam build` in its folder. There is no vanilla world foundation plugin yet: vanilla gameplay (blocks, worlds, mobs) is not built, so there is nothing of that kind to compile.

### Build the bundled plugins

```sh
rustup target add wasm32-wasip2   # once; cargo xtask plugins checks and tells you if it is missing
cargo xtask plugins
```

This builds every crate in `plugins/` for `wasm32-wasip2` and writes the packages to `plugins/target/packages/`: `loam_example_status.wasm` (server list changes), and `loam_example_skyport.wasm` with `loam_example_lobby.wasm` (a [steampunk skyport lobby](docs/guides/worlds.md#the-example-lobby-a-steampunk-skyport): the island, its effects and menu, and a match maker). `loam_example_lucky_block.wasm` is a lucky block game, set up in [examples/lucky-block](examples/lucky-block/).

### Install and enable a plugin

1. Copy the package into the plugin folder, `plugins` next to `loam.toml` by default (`plugins.dir` changes it):

   ```sh
   mkdir -p plugins
   cp plugins/target/packages/loam_example_status.wasm plugins/
   ```

2. A plugin with no setting in the config is on. By default `plugins.approve-all-permissions = true`, so every plugin gets the permissions it asks for, and the server logs a warning at start. Set it to `false` to approve permissions one by one: a plugin then stays off until its table lists each permission it requests. For the example status plugin:

   ```toml
   [plugins]
   approve-all-permissions = false

   [plugins."example:status/sample"]
   enabled = true
   permissions = { approved = ["host:players/read"] }
   ```

   Turn a plugin off with `"example:status" = false` under `[plugins]`. [`plugins/example/bedwars`](plugins/example/bedwars/README.md) is a minigame with its own map; build it with `cargo loam build` in its folder. A full config for the example plugins is in [examples/example-plugins](examples/example-plugins/).
3. Start the server. The log names each plugin that starts, and why one does not.

See [docs/guides/plugins.md](docs/guides/plugins.md) for permissions, limits, scope and worlds.

## Develop

- [CONTRIBUTING.md](CONTRIBUTING.md): how to make a change.
- [AGENTS.md](AGENTS.md): commands and rules, for humans and coding agents alike.
- [docs/](docs/README.md): design, decisions and guides.
- [SECURITY.md](SECURITY.md): how to report a flaw. The security standards are in [docs/design/security.md](docs/design/security.md).

Run the tests with `cargo nextest run --workspace` ([install nextest](https://nexte.st) once: `cargo install cargo-nextest --locked`) and the doc tests with `cargo test --workspace --doc`.

## Licence

Loam's code is MIT licensed ([LICENSE](LICENSE)). The `data/vanilla/` directory contains data from Minecraft, owned by Mojang, and is not covered by that licence. See [data/vanilla/NOTICE](data/vanilla/NOTICE). Loam is not an official Minecraft product and is not associated with Mojang or Microsoft.

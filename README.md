# Loam

Loam is an open-source Minecraft server platform, written from scratch in Rust. The name comes from loam, the rich soil that everything grows from: the core is the soil, and plugins grow on it.

## Status

Loam is at milestone **0.0.1**. A vanilla Java Edition **26.4.1** client (protocol 779) can:

- see the server in its server list, with MOTD, favicon, version and player counts;
- log in, in online mode (Mojang session check, encryption) or offline mode;
- join an empty void world and stay connected.

There is no gameplay yet: no blocks, no entities, no plugins. Loam encodes and decodes every packet of 26.4.1 in both directions, from a schema in `schema/java/`.

## Build

You need Rust. The toolchain version is pinned in `rust-toolchain.toml`, so [rustup](https://rustup.rs) installs the right one for you.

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

This needs [Java 25](https://adoptium.net) or newer and network access. It downloads the official server jar from Mojang, checks it, runs Mojang's data generator and writes `data/vanilla/26.4.1/`. Run the binary from the repository root, or set `data-dir` in the config to point at `data/vanilla`.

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

Every key, its type and its default are listed in [docs/reference/config.md](docs/reference/config.md). The guide [docs/guides/configure.md](docs/guides/configure.md) explains them.

## Run

```sh
./target/release/loam-server --config loam.toml
```

Then add `localhost` (or the server's address) in the Minecraft multiplayer screen. Stop the server with Ctrl+C; connected players see "Server closed".

Set `RUST_LOG=debug` for more detailed logs.

Offline mode (`online-mode = false`) skips the Mojang session check. Use it only for development: anyone can join with any name.

## Develop

- [CONTRIBUTING.md](CONTRIBUTING.md): how to make a change.
- [AGENTS.md](AGENTS.md): commands and rules, for humans and coding agents alike.
- [docs/](docs/README.md): design, decisions and guides.

Run the tests with `cargo test --workspace` (or `cargo nextest run --workspace`).

## Licence

Loam's code is MIT licensed ([LICENSE](LICENSE)). The `data/vanilla/` directory contains data from Minecraft, owned by Mojang, and is not covered by that licence. See [data/vanilla/NOTICE](data/vanilla/NOTICE). Loam is not an official Minecraft product and is not associated with Mojang or Microsoft.

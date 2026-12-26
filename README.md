<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="orewyn" src="docs/brand/orewyn-wordmark-on-light.svg" width="360">
</picture>

# orewyn

orewyn is an open-source Minecraft: Java Edition server platform, written from scratch in Rust. You extend it with plugins that are WebAssembly components.

> [!NOTE]
> orewyn is an early preview, not version 1.0.0. It supports one game version, **26.4.1** (protocol 779), and much of vanilla is still missing.

## What works

- Joining in online or offline mode, alone or with other players.
- Survival and creative play: building, inventories, crafting, containers, combat, hunger, redstone and vanilla commands.
- Loading vanilla worlds, including ones saved by versions from 1.18 on. Worlds can also be stored as [Linear, Polar or Slime](docs/guides/worlds.md).
- Plugins that react to players, change what they see, make their own mobs and reload while the server runs.

Many mobs spawn but do not act, you cannot ride mounts or minecarts, there is no dragon fight, and the built-in proxy is unfinished. The default world is flat; vanilla terrain needs the `fallow:world-gen` plugin, which is not part of this repository. The [run guide](docs/guides/run.md) has the full list, and the [roadmap](docs/design/roadmap.md) says what comes next.

## Quick start

You need [rustup](https://rustup.rs) and [Java 25](https://adoptium.net) or newer.

```sh
git clone https://github.com/orewyn/orewyn.git
cd orewyn
cargo build --release
cargo xtask extract-data   # downloads Mojang's server jar and extracts the data orewyn needs
./target/release/orewyn
```

Then add `localhost` in the Minecraft multiplayer screen. The first start writes `orewyn.toml` with every setting explained ([reference](docs/reference/config.md)).

## Plugins

Write one in Rust with the SDK, which is also a preview: see [getting started](docs/guides/sdk/getting-started.md).

To install one, copy its `.wasm` file into the `plugins` folder and restart. By default every plugin gets the permissions that it asks for. To approve them yourself, see the [plugin guide](docs/guides/plugins.md).

## Documentation and contributing

- [docs/](docs/README.md): guides, design and decisions.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to make a change.
- [SECURITY.md](SECURITY.md): how to report a security flaw.

## Licence

orewyn's code is [MIT licensed](LICENSE). Data extracted from Minecraft belongs to Mojang and is not covered by that licence. orewyn is not an official Minecraft product and is not associated with Mojang or Microsoft.

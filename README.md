<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/brand/orewyn-wordmark-on-dark.svg">
  <img alt="Orewyn" src="docs/brand/orewyn-wordmark-on-light.svg" width="360">
</picture>

# Orewyn

Orewyn is an open-source platform for Minecraft: Java Edition servers, written in Rust. You extend it with WebAssembly plugins.

Orewyn is modular. The core has what every game needs. By default, it does not have many vanilla features. Plugins add them.

> [!NOTE]
> Orewyn is an early preview. It supports only game version **26.4.1**, and much of vanilla is still missing.

## Run Orewyn

Each week a [release](https://github.com/orewyn/orewyn/releases) has the programs for Linux, Windows and macOS. They read the vanilla data that step 2 makes, so for now you need the code of the same release too. See [run a release](docs/guides/run.md#run-a-release).

To build it yourself, you need [rustup](https://rustup.rs), [Java 25](https://adoptium.net) or newer, and a 26.4.1 client.

1. Get the code and build it.

   ```sh
   git clone https://github.com/orewyn/orewyn.git
   cd orewyn
   cargo build --release
   ```

2. Get the vanilla data. This command downloads the server jar from Mojang.

   ```sh
   cargo xtask extract-data
   ```

3. Start the instance.

   ```sh
   ./target/release/orewyn
   ```

4. In the Minecraft multiplayer screen, add the server `localhost`.

With a [release](https://github.com/orewyn/orewyn/releases) you need no build: run `orewyn extract-data`, then `orewyn` ([Run a release](docs/guides/run.md#run-a-release)).

The server list shows **An Orewyn server**, and you can join a flat world.

The first start creates `orewyn.toml`. The [config reference](docs/reference/config.md) explains every setting.

## What works

- Online and offline mode, with several players.
- Survival and creative play: building, crafting, containers, combat, redstone and commands.
- Vanilla worlds, including worlds from 1.18 and newer. See [worlds](docs/guides/worlds.md) for other formats.
- Plugins that react to players, add mobs and reload while the instance runs.

## What does not work yet

- Many vanilla features are not in Orewyn. Plugins can add them.
- Many mobs spawn but do not move or attack.
- Players cannot ride mounts or minecarts.
- There is no dragon fight.
- The Orewyn proxy is not finished.
- Vanilla terrain needs the `fallow:world-gen` plugin, which is not in this repository.

The [run guide](docs/guides/run.md) has the full list.

## Add a plugin

> [!WARNING]
> A plugin gets only the permissions that you approve. Read them before you approve them, and install only plugins that you trust.

1. Copy the `.wasm` file into the `plugins` folder, next to `orewyn.toml`.
2. Restart the instance. A plugin that asks for permissions stays off, and the instance prints the lines that approve it.
3. Add those lines to `orewyn.toml`, then restart. The log names each plugin that starts.

See the [plugin guide](docs/guides/plugins.md). To write a plugin, see [getting started](docs/guides/sdk/getting-started.md).

## Contribute

- [CONTRIBUTING.md](CONTRIBUTING.md): how to make a change.
- [docs/](docs/README.md): guides and reference.
- [SECURITY.md](SECURITY.md): how to report a security flaw.

## Licence and contact

The Orewyn code has the [MIT licence](LICENSE).

The Orewyn contributors publish Orewyn. Write to [hello@orewyn.com](mailto:hello@orewyn.com).

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.

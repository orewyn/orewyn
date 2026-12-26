# Check with the real client

`cargo xtask client-check` starts an instance and the Minecraft 26.4.1 client on it, drives the client through what an instance does, and writes a report with a result and a screenshot for each step ([ADR-0223](../adr/ADR-0223-the-client-check-drives-the-real-client.md)).

```sh
cargo xtask client-check --accept-eula --java /path/to/jdk-25/bin/java
```

`--accept-eula` accepts the [Minecraft EULA](https://aka.ms/MinecraftEULA).

To join an instance that is already running and take screenshots, use [`cargo xtask screenshot`](screenshot.md).

## What it needs

- A JDK 25 or newer (`--java`, or `$JAVA`), with `javac` and `jar` beside `java`.
- `Xvfb`, unless `DISPLAY` names a display to use.
- A Vulkan driver. A software one is enough: `mesa-vulkan-drivers` on Debian and Ubuntu.
- Network access, for the client (about 220 MB, kept in `.cache/client/`) and, on a fresh checkout, the vanilla data, which the task extracts itself.

On Ubuntu:

```sh
sudo apt-get install xvfb mesa-vulkan-drivers
```

No Mojang account is used: the instance runs in offline mode, on `127.0.0.1`.

## Options

| Option | What it does |
|---|---|
| `--step <name>` | Runs one step, for example `--step climb` |
| `--out <dir>` | Where to write, `target/client-check/` otherwise. The folder is emptied first |
| `--version <id>` | The client's version, the one the schema targets otherwise |

## What it writes

`report.md` has a row for each step with `pass` or what went wrong, and links to the screenshot taken as the step ended. `client.log`, `instance.log` and `join.png` help to find out why. The task fails when a step fails.

## The steps

The instance runs a vanilla overworld with a fixed seed. The player is an operator, and the task looks for open flat ground to use as home. Each step starts at home in survival mode, with an empty inventory and nothing built.

| Step | Passes when |
|---|---|
| `walk`, `jump` | The player moves and the instance does not set it back |
| `swim` | The player swims in the nearest deep water and is not set back |
| `climb` | A ladder on a pillar takes the player up |
| `fly` | Two taps of jump fly in creative mode, up and forward |
| `place`, `dig` | The block is still there, or still gone, a second later: the instance agreed |
| `chest` | A diamond is in the chest after it is closed and opened again |
| `craft` | A log gives four planks at a crafting table |
| `smelt` | A furnace turns raw iron into an ingot |
| `chat`, `commands` | The client shows the answers |
| `day`, `night` | The client's clock follows `time set` and goes on |
| `glide` | An elytra glides without being set back, and ends on the ground. It runs last |

## Add a step

A step is a function in `crates/orewyn/src/bin/xtask/client/steps/` and a row in `STEPS` in its `mod.rs`. It presses keys and reads the client through `Driver`. When the agent cannot yet do or read something, add a command to `crates/orewyn/java/ClientDriver.java`, which calls the client's own classes.

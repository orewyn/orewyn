# Screenshot a running instance

`cargo xtask screenshot` joins a running instance with the Minecraft 26.4.1 client as `orewyn_camera` and saves what that player sees ([ADR-0311](../adr/ADR-0311-screenshots-of-a-running-instance.md)).

```sh
cargo xtask screenshot --accept-eula --java /path/to/jdk-25/bin/java \
    --address 127.0.0.1:25565 --out spawn.png
```

`--accept-eula` accepts the [Minecraft EULA](https://aka.ms/MinecraftEULA). The task needs what the [client check needs](client-check.md#what-it-needs): a JDK 25, a Vulkan driver, `Xvfb` or a `DISPLAY`, and network access for the first download.

The instance must run with `online-mode = false`, because the client has no account. In offline mode anyone can join under any name, so do this only on a machine or network that nobody else can reach.

## Choose the view

The task moves no player. `orewyn_camera` joins where an instance puts a player of that name: at the spawn point the first time, and where it left afterwards. To look from somewhere else, an operator or a plugin moves it while it is joined:

```sh
cargo xtask screenshot --accept-eula --follow
```

With `--follow` the task prints `joined`, then reads one PNG path per line. For each it waits for the chunks, saves the screenshot and prints `saved <path>`. Type on the instance's console between two lines, for example `gamemode spectator orewyn_camera` and `tp orewyn_camera 0 120 0 45 30`. End the input (Ctrl-D) to close the client.

## Options

| Option | What it does |
|---|---|
| `--address <host:port>` | The instance, `127.0.0.1:25565` otherwise |
| `--out <png>` | Where to save, `target/screenshot/screenshot.png` otherwise. Not used with `--follow` |
| `--follow` | Stay joined and take one screenshot for each path on standard input |
| `--distance <chunks>` | How far the client sees, 8 otherwise. A software renderer is much slower further out |
| `--java <path>` | The Java of the client, `$JAVA` or `java` otherwise |
| `--version <id>` | The client's version, the one the schema targets otherwise |

`target/screenshot/client.log` says why a run failed.

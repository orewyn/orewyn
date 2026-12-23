# Lucky blocks

Four sponges stand around the middle of a world. A player punches or right-clicks one and
something happens: a pile of gold, flight, a throw into the sky, a glass cage, or nothing. The
block comes back after a while.

| Plugin ID | Permissions |
|---|---|
| `example:lucky-block` | `host:blocks/read`, `host:blocks/write`, `host:clients/manage`, `host:clients/read`, `host:display/write`, `host:log/write`, `host:players/message`, `host:players/read`, `host:settings/read` |

In the worlds where it runs, players are put into survival, and **every dig and every use of a
block is cancelled**, so nobody can change the world. Give it a world of its own.

## Install

From the repository root:

```sh
cargo xtask plugins
cp plugins/target/packages/orewyn_example_lucky_block.wasm /path/to/instance/plugins/
```

It runs on any world. The [lucky block example](../../../examples/lucky-block/) pairs it with the
[flat world](../flat/README.md) and is ready to start.

## Configure

`scope = "world"` is required: at instance scope the plugin places no blocks. Without `worlds`
it runs in the default world only.

```toml
[plugins."example:lucky-block"]
scope = "world"
worlds = ["orewyn:lucky"]           # an entry can end with *
# Only needed with `approve-all-permissions = false`.
permissions = { approved = [
    "host:blocks/read",
    "host:blocks/write",
    "host:clients/manage",
    "host:clients/read",
    "host:display/write",
    "host:log/write",
    "host:players/message",
    "host:players/read",
    "host:settings/read",
] }
```

The settings are in `plugins/example.lucky-block/config.toml`, which the instance writes with every key
commented out:

```toml
refill-seconds = 3
```

| Setting | Default | What it does |
|---|---|---|
| `refill-seconds` | `10` | How long until an opened block comes back |
| `outcome` | random | Forces every block to give one result: `jackpot`, `wings`, `sky`, `cage` or `dud` |

A restart applies a change to a setting.

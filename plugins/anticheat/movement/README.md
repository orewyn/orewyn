# Anti-cheat: movement checks

Holds each move of a player against what the vanilla client can do, and refuses the impossible
ones. It catches flying, hovering, speed, high jumps, walking on water and teleport hacks,
impossible pitch and aimbots, moves cheaters back and kicks repeat offenders. Part of the
[orewyn anti-cheat](../README.md), which explains how each check works and when it is wrong.

| Plugin ID | Runs on | Permissions |
|---|---|---|
| `anticheat:movement` | game instance | `host:log/write`, `host:players/read`, `host:players/message`, `host:clients/read`, `host:clients/manage`, `host:blocks/read`, `host:worlds/read`, `host:settings/read` |

## Install

[Install `cargo orewyn`](../../../docs/guides/sdk/getting-started.md) once, then in this folder:

```sh
cargo orewyn build --release
cp target/orewyn/orewyn-anticheat-movement.wasm /path/to/instance/plugins/
```

## Configure

The plugin checks the worlds in `worlds`. **Without it, only the default world is checked.**

```toml
[plugins."anticheat:movement"]
worlds = ["orewyn:*"]       # every world whose name starts with orewyn:
# scope = "world"         # one copy in each world, in place of one for the instance
# Only needed with `approve-all-permissions = false`.
permissions = { approved = ["host:log/write", "host:players/read", "host:players/message", "host:clients/read", "host:clients/manage", "host:blocks/read", "host:worlds/read", "host:settings/read"] }
```

The settings are in `plugins/anticheat.movement/config.toml`, which the instance writes with every key
commented out:

```toml
predict = true            # hold each move against the vanilla rules of movement
predict-allowance = 0.3   # blocks that a player may go past the prediction in all before a setback
predict-kick-after = 10   # refused moves before a kick; 0 never kicks
max-walking = 5.0         # blocks a tick for a player who may not fly, where nothing is predicted
max-flying = 10.0         # blocks a tick at the vanilla fly speed; scales with a faster one
latency-cap-ms = 1000     # the most round trip that widens the limit; 0 turns the allowance off
kick-after = 5            # fly, pitch and speed flags before a kick; 0 never kicks
forgive-ticks = 1200      # how often one flag of each check is forgiven; 0 never forgives
setback = true            # refuse an impossible move, move a flagged player back, stop an illegal flight
aim = true                # run the aim check
alert-player = true       # tell the flagged player; the log always gets the alert
```

The values shown for the settings are the defaults. A key that is not set, or does not parse,
keeps its default. A restart applies a change.

The prediction needs `physics` in the world, such as `physics = "vanilla:physics"`
([worlds](../../../docs/guides/worlds.md)). In a world without it, and for players who may fly, only
the limits `max-walking` and `max-flying` hold.

To try the plugin without acting on players, set `kick-after = 0`, `predict-kick-after = 0`,
`setback = false` and `alert-player = false`: each flag is then only logged.

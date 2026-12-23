# Anti-cheat: movement checks

Checks each player's position and look once a tick. It catches flying, speed and teleport hacks,
impossible pitch and aimbots, moves cheaters back and kicks repeat offenders. Part of the
[Loam anti-cheat](../README.md), which explains how each check works and when it is wrong.

| Plugin ID | Runs on | Permissions |
|---|---|---|
| `anticheat:movement` | game instance | `host:log/write`, `host:players/read`, `host:players/message`, `host:clients/read`, `host:clients/manage`, `host:settings/read` |

## Install

[Install `cargo loam`](../../../docs/guides/sdk/getting-started.md) once, then in this folder:

```sh
cargo loam build --release
cp target/loam/loam-anticheat-movement.wasm /path/to/instance/plugins/
```

## Configure

The plugin checks the worlds in `worlds`. **Without it, only the default world is checked.**

```toml
[plugins."anticheat:movement"]
worlds = ["loam:*"]       # every world whose name starts with loam:
# scope = "world"         # one copy in each world, in place of one for the instance
# Only needed with `approve-all-permissions = false`.
permissions = { approved = ["host:log/write", "host:players/read", "host:players/message", "host:clients/read", "host:clients/manage", "host:settings/read"] }

[plugins."anticheat:movement".settings]
max-walking = 5.0         # blocks a tick for a player who may not fly
max-flying = 10.0         # blocks a tick at the vanilla fly speed; scales with a faster one
latency-cap-ms = 1000     # the most round trip that widens the limit; 0 turns the allowance off
kick-after = 5            # fly, pitch and speed flags before a kick; 0 never kicks
forgive-ticks = 1200      # how often one flag of each check is forgiven; 0 never forgives
setback = true            # move a flagged player back, and stop an illegal flight
aim = true                # run the aim check
alert-player = true       # tell the flagged player; the log always gets the alert
```

The values shown for the settings are the defaults. A key that is not set, or does not parse,
keeps its default. A restart applies a change.

To try the plugin without acting on players, set `kick-after = 0`, `setback = false` and
`alert-player = false`: each flag is then only logged.

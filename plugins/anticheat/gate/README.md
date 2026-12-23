# Anti-cheat: login gate

Refuses logins from bot attacks before they reach play. Part of the
[orewyn anti-cheat](../README.md), which explains how each check works and when it is wrong.

| Plugin ID | Runs on | Permissions |
|---|---|---|
| `anticheat:gate` | game instance or proxy | `host:log/write`, `host:settings/read` |

## Install

[Install `cargo orewyn`](../../../docs/guides/sdk/getting-started.md) once, then in this folder:

```sh
cargo orewyn build --release
cp target/orewyn/orewyn-anticheat-gate.wasm /path/to/instance/plugins/
```

## Configure

It works with no configuration. These are the defaults:

```toml
[plugins."anticheat:gate"]
# Only needed with `approve-all-permissions = false`.
permissions = { approved = ["host:log/write", "host:settings/read"] }
```

The settings are in `plugins/anticheat.gate/config.toml`, which the instance writes with every key
commented out:

```toml
window-ticks = 100        # ticks that a login counts for (20 ticks are one second)
per-address = 3           # logins from one address in the window; 0 turns the rule off
flood = 10                # logins from all addresses in the window that start a lockdown; 0 turns it off
lockdown-ticks = 1200     # how long a lockdown lasts after the last flood
start-grace-ticks = 1200  # after a start, floods start no lockdown for this long
```

A key that is not set, or does not parse, keeps its default. A restart applies a change.

With the defaults, a player behind the same address as three others who joined in the last five
seconds is refused and can try again. Raise `per-address` if many of your players share one
address.
